//! HiDPI: 화면 배율을 클라이언트에 알린다.
//!   - wp_fractional_scale (1.25, 1.5 같은 분수 배율. GTK4, Qt6, iced 등)
//!   - wl_surface.preferred_buffer_scale (정수 배율. 구형 앱은 올림한 값으로 그림)

use smithay::{
    delegate_fractional_scale,
    output::Scale,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::Transform,
    wayland::{
        compositor::{send_surface_state, with_states},
        fractional_scale::{with_fractional_scale, FractionalScaleHandler},
    },
};

use crate::Seon;

impl FractionalScaleHandler for Seon {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        self.sync_surface_scale(&surface);
    }
}

delegate_fractional_scale!(Seon);

impl Seon {
    pub fn scale(&self) -> f64 {
        self.space.outputs().next().map_or(1.0, |o| o.current_scale().fractional_scale())
    }

    /// 배율 변경: 출력에 반영하고 모든 표면에 다시 알림
    pub fn set_scale(&mut self, scale: f64) {
        let Some(output) = self.space.outputs().next().cloned() else { return };
        output.change_current_state(None, None, Some(Scale::Fractional(scale)), None);
        smithay::desktop::layer_map_for_output(&output).arrange();

        let mut surfaces = vec![];
        for w in self.space.elements() {
            w.with_surfaces(|s, _| surfaces.push(s.clone()));
        }
        for l in smithay::desktop::layer_map_for_output(&output).layers() {
            l.with_surfaces(|s, _| surfaces.push(s.clone()));
        }
        surfaces.extend(self.cursor.surface().cloned());
        surfaces.iter().for_each(|s| self.sync_surface_scale(s));
    }

    /// 표면 하나에 현재 배율 전달 (값이 바뀌었을 때만 실제로 전송됨)
    pub fn sync_surface_scale(&self, surface: &WlSurface) {
        let scale = self.scale();
        with_states(surface, |states| {
            with_fractional_scale(states, |fs| fs.set_preferred_scale(scale));
            send_surface_state(surface, states, scale.ceil() as i32, Transform::Normal);
        });
    }
}
