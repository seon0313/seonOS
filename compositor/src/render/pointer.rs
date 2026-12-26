//! 마우스 포인터 그리기 (무엇을 그릴지는 cursor/ 가 정한다). 배율마다 화면 픽셀에 1:1 로 맞는 그림을 만들어 두고 쓴다.

use std::collections::HashMap;
use std::time::Instant;

use seon_icons::cursor::{self, TURN};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                surface::render_elements_from_surface_tree,
                Kind,
            },
            gles::GlesRenderer,
        },
    },
    input::pointer::{CursorIcon, CursorImageStatus, CursorImageSurfaceData},
    utils::{Physical, Point, Rectangle, Scale, Transform},
    wayland::compositor::with_states,
};

use super::Elem;
use crate::{cursor::art, Seon};

/// 도는 포인터 한 바퀴의 장면 수 (60fps)
const FRAMES: u64 = 48;

/// 그림과 클릭 지점
type Art = (MemoryRenderBuffer, Point<i32, Physical>);

pub struct Pointer {
    /// (이름, 장면) → 그림
    art: HashMap<(&'static str, u64), Option<Art>>,
    scale: f64,
    start: Instant,
}

impl Pointer {
    pub fn new() -> Self {
        Self { art: HashMap::new(), scale: 0.0, start: Instant::now() }
    }

    /// 그림 조각과, 도는 중이라 다음 프레임도 그려야 하는지
    pub fn elements(&mut self, renderer: &mut GlesRenderer, state: &Seon, scale: Scale<f64>, now: Instant) -> (Vec<Elem>, bool) {
        let Some(pointer) = state.seat.get_pointer().filter(|_| state.cursor.seen) else { return (vec![], false) };
        let at: Point<i32, Physical> = pointer.current_location().to_physical(scale).to_i32_round();
        let icon = match &state.cursor.image {
            CursorImageStatus::Hidden => return (vec![], false),
            CursorImageStatus::Named(icon) => *icon,
            CursorImageStatus::Surface(_) => match state.cursor.surface() {
                Some(surface) => {
                    let hot = with_states(surface, |s| s.data_map.get::<CursorImageSurfaceData>().map_or((0, 0).into(), |d| d.lock().unwrap().hotspot));
                    let at = at - hot.to_f64().to_physical(scale).to_i32_round();
                    return (render_elements_from_surface_tree(renderer, surface, at, scale, 1.0, Kind::Cursor), false);
                }
                // 그림을 준 앱이 사라졌다
                None => CursorIcon::Default,
            },
        };
        if self.scale != scale.x {
            self.scale = scale.x;
            self.art.clear();
        }
        let cursor = cursor::find(icon.name());
        let turn = (now - self.start).as_millis() as u64 % TURN;
        let frame = if cursor.spin.is_some() { turn * FRAMES / TURN } else { 0 };
        let art = self.art.entry((cursor.name, frame)).or_insert_with(|| {
            let a = art::draw(cursor, frame as f64 / FRAMES as f64, scale.x)?;
            let side = a.pixels.width() as i32;
            // tiny-skia: RGBA (premultiplied) = DRM Abgr8888
            let buffer = MemoryRenderBuffer::from_slice(a.pixels.data(), Fourcc::Abgr8888, (side, side), 1, Transform::Normal, None);
            Some((buffer, a.hot.into()))
        });
        let Some((buffer, hot)) = art else { return (vec![], false) };
        let side = (art::CANVAS as f64 * scale.x).round();
        let src = Rectangle::from_size((side, side).into());
        let size = (art::CANVAS, art::CANVAS).into();
        let elem = MemoryRenderBufferRenderElement::from_buffer(renderer, (at - *hot).to_f64(), buffer, None, Some(src), Some(size), Kind::Cursor);
        (elem.ok().map(Elem::from).into_iter().collect(), cursor.spin.is_some())
    }
}
