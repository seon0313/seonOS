use std::time::Duration;

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, element::surface::WaylandSurfaceRenderElement, gles::GlesRenderer},
        winit::{self, WinitEvent},
    },
    desktop::{layer_map_for_output, space::render_output},
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
    utils::{Rectangle, Transform},
};

use crate::Seon;

const BG_COLOR: [f32; 4] = [0.1, 0.1, 0.12, 1.0];

pub fn init(event_loop: &mut EventLoop<Seon>, state: &mut Seon) -> Result<(), Box<dyn std::error::Error>> {
    let (mut backend, winit) = winit::init::<GlesRenderer>()?;

    let mode = Mode { size: backend.window_size(), refresh: 60_000 };
    let output = Output::new(
        "winit".into(),
        PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "seonOS".into(), model: "winit".into() },
    );
    let _global = output.create_global::<Seon>(&state.display_handle);
    output.change_current_state(Some(mode), Some(Transform::Flipped180), None, Some((0, 0).into()));
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));

    let mut damage_tracker = OutputDamageTracker::from_output(&output);

    event_loop.handle().insert_source(winit, move |event, _, state| match event {
        WinitEvent::Resized { size, .. } => {
            output.change_current_state(Some(Mode { size, refresh: 60_000 }), None, None, None);
            layer_map_for_output(&output).arrange();
        }
        WinitEvent::Input(event) => state.process_input_event(event),
        WinitEvent::Redraw => {
            let size = backend.window_size();
            {
                let (renderer, mut fb) = backend.bind().unwrap();
                // Space 의 창 + layer-shell 표면(바/독/런처)을 함께 그린다
                render_output::<_, WaylandSurfaceRenderElement<GlesRenderer>, _, _>(
                    &output, renderer, &mut fb, 1.0, 0, [&state.space], &[], &mut damage_tracker, BG_COLOR,
                )
                .unwrap();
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

            state.space.refresh();
            state.popups.cleanup();
            let _ = state.display_handle.flush_clients();
            backend.window().request_redraw();
        }
        WinitEvent::CloseRequested => state.loop_signal.stop(),
        _ => (),
    })?;

    Ok(())
}
