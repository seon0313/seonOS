//! 앱 아이콘 그리기: SVG 를 지금 크기와 위치(픽셀의 소수점까지)에 맞춰 그때그때 픽셀로 만든다.
//! 미리 만든 그림을 늘리지 않으므로 커지는 동안에도 또렷하고, 1픽셀씩 끊겨 움직이지 않는다.

use std::collections::HashMap;

use iced::advanced::image::{Handle, Image};
use iced::Rectangle;
use resvg::{tiny_skia, usvg};
use seon_theme::superellipse_rect;

use crate::apps::APPS;

pub struct Art {
    /// (보통, 누른 모습)
    trees: Vec<(usvg::Tree, usvg::Tree)>,
    /// 같은 크기·위치면 다시 쓰기 (가만히 있을 때)
    cache: HashMap<Key, (Handle, u32)>,
}

/// 앱, 눌림, 크기와 픽셀 안 위치 (1/16 픽셀 단위)
type Key = (usize, bool, i32, i32, i32);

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

impl Art {
    pub fn new() -> Self {
        let parse = |s: String| usvg::Tree::from_str(&s, &usvg::Options::default()).expect("dock icon svg");
        let trees = APPS.iter().map(|a| [false, true].map(|p| parse(svg(a.icon.base, a.icon.edge, a.icon.art, p))).into()).collect();
        Self { trees, cache: HashMap::new() }
    }

    /// (x, y) 에 size 크기로 놓일 아이콘 (논리 좌표). 돌려주는 사각형은 화면 픽셀에 딱 맞는다
    pub fn icon(&mut self, i: usize, pressed: bool, x: f32, y: f32, size: f32, scale: f32) -> (Image, Rectangle) {
        let q = |v: f32| (v * scale * 16.0).round() as i32;
        let (qx, qy, qs) = (q(x), q(y), q(size));
        let key = (i, pressed, qs, qx.rem_euclid(16), qy.rem_euclid(16));
        let px = |v: i32| v as f32 / 16.0;
        let side = |frac: i32| ((frac + qs) as f32 / 16.0).ceil() as u32;
        let (w, h) = (side(key.3), side(key.4));
        let tree = if pressed { &self.trees[i].1 } else { &self.trees[i].0 };
        let (handle, unused) = self.cache.entry(key).or_insert_with(|| {
            let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1)).unwrap();
            let k = px(qs) / 64.0;
            resvg::render(tree, tiny_skia::Transform::from_row(k, 0.0, 0.0, k, px(key.3), px(key.4)), &mut pixmap.as_mut());
            (Handle::from_rgba(w.max(1), h.max(1), straight(&pixmap)), 0)
        });
        *unused = 0;
        // 렌더러가 소수점을 버리므로 아주 조금 안쪽으로
        let at = |v: i32| (v.div_euclid(16) as f32 + 0.01) / scale;
        let bounds = Rectangle { x: at(qx), y: at(qy), width: w as f32 / scale, height: h as f32 / scale };
        (Image::new(handle.clone()).filter_method(iced::advanced::image::FilterMethod::Nearest).snap(true), bounds)
    }

    /// 프레임이 끝날 때: 한동안 안 쓴 그림은 버린다
    pub fn trim(&mut self) {
        self.cache.retain(|_, (_, unused)| {
            *unused += 1;
            *unused < 4
        });
    }
}
