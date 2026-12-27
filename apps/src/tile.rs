//! 아이콘의 판: 부드러운 둥근 네모 바탕 + 그림 + 얇은 테두리 (64×64).

use resvg::tiny_skia;
use seon_theme::superellipse_rect;

/// 바깥 모양: 64×64 안의 부드러운 둥근 네모
const RADIUS: f32 = 21.8;
const CORNER: f32 = 3.1;

/// 바탕색 + 그림 + 테두리 → 판 하나 (런처의 아이콘도 같은 모양)
pub fn svg(base: &str, line: &str, art: &str, pressed: bool) -> String {
    let tile = superellipse_rect(64.0, 64.0, RADIUS, CORNER);
    // 테두리는 선이 아니라 바깥 - 안쪽 모양으로 칠한다 (1픽셀보다 가는 선은 자리가 어긋나게 그려진다)
    let inner = superellipse_rect(62.0, 62.0, RADIUS - 1.0, CORNER);
    // 누르는 동안 살짝 어둡게 (밝기 0.82)
    let shade = if pressed { format!(r#"<path d="{tile}" fill="black" fill-opacity="0.18"/>"#) } else { String::new() };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><clipPath id="t"><path d="{tile}"/></clipPath></defs><path d="{tile}" fill="{base}"/><g clip-path="url(#t)">{art}</g><mask id="e"><rect width="64" height="64" fill="white"/><path d="{inner}" transform="translate(1 1)" fill="black"/></mask><path d="{tile}" fill="{line}" mask="url(#e)"/>{shade}</svg>"#
    )
}

/// premultiplied → 보통 알파
pub fn straight(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
    let rgba = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    rgba.collect()
}
