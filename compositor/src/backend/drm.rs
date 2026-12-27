//! 모니터에 바로 그리기: DRM/KMS(화면) + libinput(키보드, 마우스) + logind(그 장치들을 쓸 권한, seat.rs).
//!
//! 화면이 아직 남의 것일 때도(로그인 화면이 떠 있는 동안 뒤에서 준비되는 세션) 켜질 수 있다. 그동안은 보이지 않는 그림에
//! 그려서 배경, 상단바, 독을 준비해 두고, 화면을 넘겨받으면 바로 첫 그림을 낸다.
//!
//! 모드(해상도, 주사율)와 연결을 앞사람이 쓰던 그대로 이어받으므로 화면이 꺼졌다 켜지지 않는다.
//! 화면을 끄는 일은 하지 않는다: 넘겨줄 때도 마지막 그림을 그대로 둔다.
//!
//! 지금은 모니터 하나만 쓴다 (먼저 연결된 것).

use std::{cell::RefCell, rc::Rc, time::Duration};

use smithay::{
    backend::{
        allocator::{
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
            Fourcc,
        },
        drm::{DrmDevice, DrmDeviceFd, DrmEvent, GbmBufferedSurface},
        egl::{EGLContext, EGLDisplay},
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{
            damage::OutputDamageTracker,
            gles::{GlesRenderer, GlesTexture},
            Bind, Offscreen,
        },
        session::Session,
        udev::{all_gpus, primary_gpu, UdevBackend, UdevEvent},
    },
    desktop::layer_map_for_output,
    output::{Mode as OutputMode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::{
            channel,
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        drm::control::{connector, crtc, Device as _, Mode, ModeTypeFlags},
        input::Libinput,
        rustix::fs::OFlags,
    },
    utils::{DeviceFd, Transform},
};

use super::{seat::Logind, send_frames, winit::gpu_name, Fail, Redraw};
use crate::{render, Seon};

type Surface = GbmBufferedSurface<GbmAllocator<DrmDeviceFd>, ()>;

/// 화면이 아직 남의 것일 때 이 간격으로 그려 본다
const REHEARSAL: Duration = Duration::from_millis(40);

/// 어느 단자에 어떤 모드로
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pipe {
    connector: connector::Handle,
    crtc: crtc::Handle,
    mode: Mode,
}

struct Screen {
    device: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
    renderer: GlesRenderer,
    effects: render::Effects,
    damage: OutputDamageTracker,
    output: Output,
    pipe: Pipe,
    /// 화면에 내는 그림들. 넘겨준 뒤에도 다음에 넘겨받을 때까지 둔다
    surface: Option<Surface>,
    /// 낸 그림이 아직 화면에 나가지 않았다
    waiting: bool,
    /// 화면을 넘겨받기 전에 그려 보는 곳. 한 번 넘겨받은 뒤로는 쓰지 않는다
    rehearsal: Option<GlesTexture>,
}

pub fn init(event_loop: &mut EventLoop<'static, Seon>, state: &mut Seon) -> Result<Redraw, Fail> {
    let (mut session, seat_events) = Logind::new().map_err(|e| format!("장치를 쓸 권한을 얻지 못했다 (로그인 세션 안에서 띄워야 한다): {e}"))?;
    let seat = session.seat();
    let handle = event_loop.handle();

    // 다른 스레드(바탕화면 준비)가 다시 그려 달라고 할 때
    let (ready, woken) = channel::channel::<()>();
    handle.insert_source(woken, |_, _, state| state.redraw())?;

    let gpus = primary_gpu(&seat)?.into_iter().chain(all_gpus(&seat)?);
    let mut found: Result<_, Fail> = Err("그래픽 장치가 없다".into());
    for path in gpus {
        found = open(&mut session, &path, ready.clone()).map_err(|e| format!("{}: {e}", path.display()).into());
        match &found {
            Ok(_) => break,
            Err(e) => tracing::warn!("{e}"),
        }
    }
    let (screen, drm_events) = found?;
    let _global = screen.output.create_global::<Seon>(&state.display_handle);
    state.space.map_output(&screen.output, (0, 0));
    let screen = Rc::new(RefCell::new(screen));

    let s = screen.clone();
    handle.insert_source(drm_events, move |event, _, state| match event {
        DrmEvent::VBlank(_) => {
            let mut s = s.borrow_mut();
            // 화면을 넘겨주기 전에 낸 것의 소식이 늦게 오기도 한다
            if std::mem::take(&mut s.waiting) {
                if let Some(Err(e)) = s.surface.as_mut().map(|s| s.frame_submitted()) {
                    tracing::warn!("그림을 내지 못했다: {e}");
                }
                state.first_frame_out();
            }
        }
        DrmEvent::Error(e) => tracing::warn!("화면 장치 오류: {e}"),
    })?;

    let mut libinput = Libinput::new_with_udev(LibinputSessionInterface::from(session.clone()));
    let input = LibinputInputBackend::new(libinput.clone());
    handle.insert_source(input, |mut event, _, state| {
        if let InputEvent::DeviceAdded { device } = &mut event {
            // 터치패드: 두드리면 클릭
            if device.config_tap_finger_count() > 0 {
                let _ = device.config_tap_set_enabled(true);
            }
        }
        state.process_input_event(event);
    })?;

    // 모니터를 꽂거나 뺐다
    let (s, connected) = (screen.clone(), UdevBackend::new(&seat)?);
    handle.insert_source(connected, move |event, _, state| {
        if let UdevEvent::Changed { .. } = event {
            s.borrow_mut().rescan(state);
        }
    })?;

    // 화면이 우리 것이 되거나, 남에게 넘어간다
    let mut listening = false;
    let mut turn = {
        let screen = screen.clone();
        let mut now = false;
        move |state: &mut Seon, active: bool| {
            if std::mem::replace(&mut now, active) == active {
                return;
            }
            if active {
                let done = if std::mem::replace(&mut listening, true) { libinput.resume() } else { libinput.udev_assign_seat(&seat) };
                if done.is_err() {
                    tracing::error!("키보드와 마우스를 열지 못했다");
                }
                if let Err(e) = screen.borrow_mut().take_over() {
                    tracing::error!("화면을 넘겨받지 못했다: {e}");
                }
            } else {
                libinput.suspend();
                screen.borrow_mut().give_up();
            }
            state.on_screen(active);
        }
    };
    if session.is_active() {
        turn(state, true);
    }
    handle.insert_source(seat_events, move |event, _, state| {
        if let channel::Event::Msg(active) = event {
            turn(state, active);
        }
    })?;

    // 화면을 넘겨받기 전에는 시계에 맞춰 그려 본다 (그릴 일이 있을 때만)
    let s = screen.clone();
    handle.insert_source(Timer::from_duration(REHEARSAL), move |_, _, state| {
        let mut s = s.borrow_mut();
        if s.rehearsal.is_none() {
            return TimeoutAction::Drop;
        }
        if state.dirty {
            s.rehearse(state);
        }
        TimeoutAction::ToDuration(REHEARSAL)
    })?;

    Ok(Box::new(move |state| {
        if let Some(n) = state.switch_terminal.take() {
            if let Err(e) = session.change_vt(n) {
                tracing::warn!("tty{n} 로 옮기지 못했다: {e}");
            }
        }
        screen.borrow_mut().draw(state);
    }))
}

fn open(session: &mut Logind, path: &std::path::Path, ready: channel::Sender<()>) -> Result<(Screen, smithay::backend::drm::DrmDeviceNotifier), Fail> {
    let fd = session.open(path, OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK)?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    // false = 지금 켜져 있는 화면을 끄지 않는다
    let (mut device, events) = DrmDevice::new(fd.clone(), false)?;
    let (pipe, name, millimeters) = find_pipe(&device, None).ok_or("연결된 모니터가 없다")?;
    // 화면을 넘겨받기 전까지는 손대지 않는다
    device.pause();

    let gbm = GbmDevice::new(fd)?;
    // Safety: gbm 장치는 화면(Screen)과 함께 끝까지 살아 있다
    let display = unsafe { EGLDisplay::new(gbm.clone())? };
    let mut renderer = unsafe { GlesRenderer::new(EGLContext::new(&display)?)? };
    if let Some(name) = gpu_name(&mut renderer) {
        std::env::set_var("SEONOS_GPU", name);
    }

    let output = Output::new(name, PhysicalProperties { size: millimeters.into(), subpixel: Subpixel::Unknown, make: "seonOS".into(), model: "monitor".into() });
    let mode = output_mode(pipe.mode);
    output.change_current_state(Some(mode), Some(Transform::Normal), Some(Scale::Fractional(1.0)), Some((0, 0).into()));
    output.set_preferred(mode);
    let effects = render::Effects::new(&mut renderer, move || {
        let _ = ready.send(());
    });
    let damage = OutputDamageTracker::from_output(&output);
    let rehearsal = Offscreen::<GlesTexture>::create_buffer(&mut renderer, Fourcc::Abgr8888, (mode.size.w, mode.size.h).into()).ok();
    Ok((Screen { device, gbm, renderer, effects, damage, output, pipe, surface: None, waiting: false, rehearsal }, events))
}

fn output_mode(mode: Mode) -> OutputMode {
    let (w, h) = mode.size();
    OutputMode { size: (w as i32, h as i32).into(), refresh: (mode.vrefresh() * 1000) as i32 }
}

/// 쓸 모니터를 고른다. `keep` 이 아직 연결돼 있으면 그대로. 돌려주는 것: 단자와 모드, 이름, 크기(mm)
fn find_pipe(device: &DrmDevice, keep: Option<connector::Handle>) -> Option<(Pipe, String, (i32, i32))> {
    let resources = device.resource_handles().ok()?;
    let mut infos: Vec<_> = resources.connectors().iter().filter_map(|c| device.get_connector(*c, true).ok()).filter(|c| c.state() == connector::State::Connected && !c.modes().is_empty()).collect();
    infos.sort_by_key(|c| Some(c.handle()) != keep);
    infos.into_iter().find_map(|c| {
        let mode = *c.modes().iter().find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED)).unwrap_or(&c.modes()[0]);
        // 지금 이 단자를 켜고 있는 것 먼저 (바꾸면 화면이 깜빡인다)
        let now = c.current_encoder().and_then(|e| device.get_encoder(e).ok()).and_then(|e| e.crtc());
        let able = c.encoders().iter().filter_map(|e| device.get_encoder(*e).ok()).flat_map(|e| resources.filter_crtcs(e.possible_crtcs()));
        let crtc = now.into_iter().chain(able).next()?;
        let (w, h) = c.size().unwrap_or((0, 0));
        let name = format!("{}-{}", c.interface().as_str(), c.interface_id());
        Some((Pipe { connector: c.handle(), crtc, mode }, name, (w as i32, h as i32)))
    })
}

impl Screen {
    /// 화면을 넘겨받았다. 앞사람의 그림은 우리가 첫 그림을 낼 때까지 그대로 보인다
    fn take_over(&mut self) -> Result<(), Fail> {
        // 지난번 그림은 우리가 멈춰 있는 동안 버린다 (켜진 채로 버리면 화면을 끈다)
        self.surface = None;
        self.device.activate(false)?;
        self.rehearsal = None;
        self.waiting = false;
        let Pipe { crtc, mode, connector } = self.pipe;
        let drm = self.device.create_surface(crtc, mode, &[connector])?;
        let allocator = GbmAllocator::new(self.gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT);
        let formats = self.renderer.egl_context().dmabuf_render_formats().clone();
        self.surface = Some(GbmBufferedSurface::new(drm, allocator, &[Fourcc::Argb8888, Fourcc::Abgr8888], formats)?);
        Ok(())
    }

    /// 화면이 남에게 넘어갔다. 다음 사람이 첫 그림을 낼 때까지 우리 것이 보이므로 버리지 않고 둔다
    /// (보이고 있는 그림을 버리면 커널이 화면을 끈다)
    fn give_up(&mut self) {
        self.device.pause();
        self.waiting = false;
    }

    /// 모니터를 꽂거나 뺐다: 쓰던 것이 없어졌으면 다른 것으로
    fn rescan(&mut self, state: &mut Seon) {
        let Some((pipe, ..)) = find_pipe(&self.device, Some(self.pipe.connector)) else { return };
        if pipe == self.pipe {
            return;
        }
        self.pipe = pipe;
        let mode = output_mode(pipe.mode);
        self.output.change_current_state(Some(mode), None, None, None);
        self.output.set_preferred(mode);
        layer_map_for_output(&self.output).arrange();
        if self.surface.is_some() && self.device.is_active() {
            self.device.pause();
            if let Err(e) = self.take_over() {
                tracing::error!("새 모니터를 켜지 못했다: {e}");
            }
        }
        state.redraw();
    }

    /// 한 프레임을 그려서 화면에 낸다. 앞의 것이 아직 나가지 않았으면 나간 뒤에 다시 불린다
    fn draw(&mut self, state: &mut Seon) {
        if self.waiting || !state.dirty {
            return;
        }
        let Some(surface) = self.surface.as_mut().filter(|_| self.device.is_active()) else { return };
        let (mut buffer, _) = match surface.next_buffer() {
            Ok(b) => b,
            Err(e) => return tracing::warn!("그릴 곳이 없다: {e}"),
        };
        state.dirty = false;
        let scene_dirty = std::mem::take(&mut state.scene_dirty);
        let moving = match self.renderer.bind(&mut buffer) {
            Ok(mut fb) => render::render(&mut self.renderer, &mut fb, &mut self.damage, &mut self.effects, state, &self.output, scene_dirty),
            Err(e) => return tracing::warn!("그릴 수 없다: {e}"),
        };
        match surface.queue_buffer(moving.sync.clone(), None, ()) {
            Ok(()) => self.waiting = true,
            Err(e) => tracing::warn!("그림을 내지 못했다: {e}"),
        }
        after(state, &self.output, moving);
    }

    fn rehearse(&mut self, state: &mut Seon) {
        let Some(texture) = &mut self.rehearsal else { return };
        state.dirty = false;
        let scene_dirty = std::mem::take(&mut state.scene_dirty);
        let Ok(mut fb) = self.renderer.bind(texture) else { return };
        let moving = render::render(&mut self.renderer, &mut fb, &mut self.damage, &mut self.effects, state, &self.output, scene_dirty);
        drop(fb);
        after(state, &self.output, moving);
    }
}

fn after(state: &mut Seon, output: &Output, moving: render::Moving) {
    state.login.painted = moving.painted;
    if moving.scene {
        state.redraw();
    } else if moving.pointer {
        state.redraw_pointer();
    }
    send_frames(state, output);
}
