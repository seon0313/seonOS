//! 포인터 SVG → 픽셀. 화면 배율에 맞는 크기로 그리고, 클릭 지점이 픽셀 경계에 딱 오게 맞춘다.

use resvg::{tiny_skia, usvg};
use seon_icons::cursor::{Cursor, GRID, SIZE};

/// 그림판 한 변 (논리 픽셀). 그림보다 조금 넉넉해서 픽셀에 맞추느라 밀려도 잘리지 않는다
pub const CANVAS: i32 = 30;

pub struct Art {
    /// RGBA, 색에 투명도가 곱해진 것
    pub pixels: tiny_skia::Pixmap,
    /// 클릭 지점 (픽셀)
    pub hot: (i32, i32),
}

/// 화면 배율 scale 에서의 모습. turn = 도는 부분이 돈 정도 (0~1)
pub fn draw(cursor: &Cursor, turn: f64, scale: f64) -> Option<Art> {
    let tree = usvg::Tree::from_str(&cursor.turned(turn), &usvg::Options::default()).ok()?;
    let side = (CANVAS as f64 * scale).round() as u32;
    let mut pixels = tiny_skia::Pixmap::new(side, side)?;
    let k = SIZE / GRID * scale;
    let hot = (cursor.hot.0 * k, cursor.hot.1 * k);
    let snapped = (hot.0.ceil(), hot.1.ceil());
    let to_pixels = tiny_skia::Transform::from_row(k as f32, 0.0, 0.0, k as f32, (snapped.0 - hot.0) as f32, (snapped.1 - hot.1) as f32);
    resvg::render(&tree, to_pixels, &mut pixels.as_mut());
    Some(Art { pixels, hot: (snapped.0 as i32, snapped.1 as i32) })
}
