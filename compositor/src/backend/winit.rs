use std::{cell::RefCell, ffi::CStr, rc::Rc, time::Duration};

use smithay::{
    backend::{
        input::{AbsolutePositionEvent, InputEvent},
        renderer::{damage::OutputDamageTracker, gles::{ffi, GlesRenderer}},
        winit::{self, WinitEvent},
    },
    desktop::{layer_map_for_output, utils::send_frames_surface_tree},
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::calloop::{
        channel,
        timer::{TimeoutAction, Timer},
        EventLoop, RegistrationToken,
    },
    utils::{Physical, Point, Rectangle, Transform},
};

use crate::{render, Seon};

/// 돌려주는 함수를 부르면 다음 프레임을 그린다
pub fn init(event_loop: &mut EventLoop<'static, Seon>, state: &mut Seon) -> Result<impl Fn(), Box<dyn std::error::Error>> {
    let (mut backend, winit) = winit::init::<GlesRenderer>()?;
    // 바깥 데스크톱의 포인터는 숨기고 우리 것을 그린다 (cursor/)
    backend.window().set_cursor_visible(false);

    // 설정 앱의 "이 컴퓨터 정보"에 보여줄 그래픽 이름 (자식 프로그램에 환경 변수로 전해진다)
    if let Some(name) = gpu_name(backend.renderer()) {
        std::env::set_var("SEONOS_GPU", name);
    }

    let mode = Mode { size: backend.window_size(), refresh: 60_000 };
    let output = Output::new(
        "winit".into(),
        PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "seonOS".into(), model: "winit".into() },
    );
    let _global = output.create_global::<Seon>(&state.display_handle);
    output.change_current_state(Some(mode), Some(Transform::Flipped180), None, Some((0, 0).into()));
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));

    // 다른 스레드(바탕화면 준비)가 다시 그려 달라고 할 때
    let (ready, woken) = channel::channel::<()>();
    event_loop.handle().insert_source(woken, |_, _, state| state.redraw())?;

    let mut damage_tracker = OutputDamageTracker::from_output(&output);
    let mut effects = render::Effects::new(backend.renderer(), move || {
        let _ = ready.send(());
    });
    let mut edge = Edge::default();
    let backend = Rc::new(RefCell::new(backend));
    let window = backend.clone();

    event_loop.handle().insert_source(winit, move |event, _, state| match event {
        WinitEvent::Resized { size, .. } => {
            output.change_current_state(Some(Mode { size, refresh: 60_000 }), None, None, None);
            layer_map_for_output(&output).arrange();
            state.redraw();
        }
        WinitEvent::Input(event) => {
            if let InputEvent::PointerMotionAbsolute { event } = &event {
                let size = backend.borrow().window_size();
                edge.moved(state, Point::from((event.x(), event.y())), (size.w as f64, size.h as f64));
            }
            state.process_input_event(event);
        }
        WinitEvent::Redraw => {
            state.dirty = false;
            let scene_dirty = std::mem::take(&mut state.scene_dirty);
            let mut backend = backend.borrow_mut();
            let size = backend.window_size();
            {
                let (renderer, mut fb) = backend.bind().unwrap();
                let moving = render::render(renderer, &mut fb, &mut damage_tracker, &mut effects, state, &output, scene_dirty);
                // 아직 움직이는 중
                if moving.scene {
                    state.redraw();
                } else if moving.pointer {
                    state.redraw_pointer();
                }
            }
            backend.submit(Some(&[Rectangle::from_size(size)])).unwrap();

            // 클라이언트에게 "다음 프레임 그려도 됨" 알림
            let time = state.start_time.elapsed();
            for window in state.space.elements() {
                window.send_frame(&output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
            }
            for layer in layer_map_for_output(&output).layers() {
                layer.send_frame(&output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
            }
            if let Some(surface) = state.cursor.surface() {
                send_frames_surface_tree(surface, &output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
            }
        }
        WinitEvent::CloseRequested => state.loop_signal.stop(),
        _ => (),
    })?;

    Ok(move || window.borrow().window().request_redraw())
}

fn gpu_name(renderer: &mut GlesRenderer) -> Option<String> {
    let name = renderer.with_context(|gl| unsafe {
        let name = gl.GetString(ffi::RENDERER);
        (!name.is_null()).then(|| CStr::from_ptr(name.cast()).to_string_lossy().into_owned())
    });
    name.ok().flatten()
}

/// 마우스가 이 창 밖으로 나간 것 알아채기.
/// smithay 의 winit 백엔드는 "나감"을 알려주지 않아서, 가장자리 쪽으로 움직이다 창 안에서 소식이 끊기면 나간 것으로 본다
/// (안 그러면 독 아래로 마우스를 뺐을 때 아이콘이 커진 채로 남는다)
#[derive(Default)]
struct Edge {
    last: Point<f64, Physical>,
    timer: Option<RegistrationToken>,
}

const NEAR: f64 = 60.0;

impl Edge {
    fn moved(&mut self, state: &mut Seon, at: Point<f64, Physical>, (w, h): (f64, f64)) {
        if let Some(timer) = self.timer.take() {
            state.loop_handle.remove(timer);
        }
        let step = at - self.last;
        self.last = at;
        // 같은 빠르기로 한 번 더 움직이면 창 밖인가 (순간 이동하듯 온 경우는 빼고 NEAR 안에서만)
        let reach = |s: f64| s.clamp(-NEAR, NEAR) + s.signum();
        let next = at + Point::from((reach(step.x), reach(step.y)));
        if next.x < 0.0 || next.y < 0.0 || next.x >= w || next.y >= h {
            let timer = Timer::from_duration(Duration::from_millis(120));
            self.timer = state.loop_handle.insert_source(timer, |_, _, state| {
                state.pointer_left();
                TimeoutAction::Drop
            }).ok();
        }
    }
}
