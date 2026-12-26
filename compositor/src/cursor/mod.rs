//! 마우스 포인터. 바깥 시스템의 포인터를 숨기고 컴포지터가 직접 그린다.
//!
//!   mod.rs   - 지금 포인터가 무엇인지 (앱의 요청 처리)
//!   art.rs   - SVG → 픽셀
//!   theme.rs - 스스로 포인터를 그리는 앱도 같은 모양을 쓰게 테마 파일로 내보내기
//!
//! 앱이 모양을 정하는 길은 셋: 이름으로 부탁하기(cursor-shape), 직접 그린 그림(wl_pointer.set_cursor), 숨기기.
//! 앱이 없는 곳(바탕화면, 타이틀바)에서는 기본 화살표. 그리는 일은 render/pointer.rs.

pub mod art;
pub mod theme;

use smithay::{
    delegate_cursor_shape,
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::IsAlive,
    wayland::{
        compositor::{with_states, SurfaceAttributes},
        tablet_manager::TabletSeatHandler,
    },
};

use crate::Seon;

pub struct Cursor {
    pub image: CursorImageStatus,
    /// 마우스가 한 번이라도 움직였나 (그 전에는 어디 있는지 모르니 그리지 않는다)
    pub seen: bool,
}

impl Default for Cursor {
    fn default() -> Self {
        Self { image: CursorImageStatus::default_named(), seen: false }
    }
}

impl Cursor {
    /// 앱이 직접 그린 포인터 표면
    pub fn surface(&self) -> Option<&WlSurface> {
        match &self.image {
            CursorImageStatus::Surface(s) if s.alive() => Some(s),
            _ => None,
        }
    }
}

impl Seon {
    pub fn set_cursor(&mut self, image: CursorImageStatus) {
        if self.cursor.image != image || matches!(image, CursorImageStatus::Surface(_)) {
            self.cursor.image = image;
            self.redraw_pointer();
        }
    }

    /// 표면이 포인터 그림이면 처리하고 true
    pub fn cursor_commit(&mut self, surface: &WlSurface) -> bool {
        if self.cursor.surface() != Some(surface) {
            return false;
        }
        // 그림을 붙이는 자리를 옮기면 클릭 지점도 그만큼 옮긴다
        with_states(surface, |states| {
            let delta = states.cached_state.get::<SurfaceAttributes>().current().buffer_delta.take();
            if let (Some(delta), Some(image)) = (delta, states.data_map.get::<CursorImageSurfaceData>()) {
                image.lock().unwrap().hotspot -= delta;
            }
        });
        self.redraw_pointer();
        true
    }
}

impl TabletSeatHandler for Seon {}
delegate_cursor_shape!(Seon);
