//! 타이틀바 그리기: 상태(폭, 배율, 제목, 포커스, 호버, 버튼 위치)로 SVG 를 만들고 resvg 로 픽셀화.
//! 상태가 같으면 창에 붙여둔 캐시를 그대로 쓴다.

use std::{
    cell::RefCell,
    sync::{Arc, OnceLock},
};

use resvg::{tiny_skia, usvg};
use seon_config::ButtonSide;
use seon_icons::{glyph, Glyph};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                Kind,
            },
            gles::GlesRenderer,
        },
    },
    desktop::Window,
    utils::{Logical, Point, Rectangle, Scale, Transform},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use super::{layout, Button, Hit, TITLE_H};
use crate::Seon;

use seon_theme::{color, window::{LIGHT, RADIUS}, Mode};

/// 이 값이 같으면 다시 그리지 않는다
#[derive(Clone, PartialEq)]
struct Look {
    width: i32,
    scale: f64,
    title: String,
    focused: bool,
    hover: Option<Hit>,
    side: ButtonSide,
    mode: Mode,
}

type Cache = RefCell<Option<(Look, MemoryRenderBuffer)>>;

/// 창(geo = 본문 영역) 바로 위에 붙는 타이틀바
pub fn titlebar(
    renderer: &mut GlesRenderer,
    state: &Seon,
    window: &Window,
    geo: Rectangle<i32, Logical>,
    scale: Scale<f64>,
    shown: crate::render::plate::Look,
) -> Option<MemoryRenderBufferRenderElement<GlesRenderer>> {
    let surface = window.toplevel()?.wl_surface().clone();
    let look = Look {
        width: geo.size.w,
        scale: scale.x,
        title: with_states(&surface, |s| s.data_map.get::<XdgToplevelSurfaceData>()?.lock().ok()?.title.clone()).unwrap_or_default(),
        focused: state.seat.get_keyboard()?.current_focus().as_ref() == Some(&surface),
        hover: state.deco_hover.as_ref().filter(|(w, _)| w == window).map(|(_, h)| *h),
        side: state.settings.buttons,
        mode: state.settings.mode,
    };

    window.user_data().insert_if_missing(Cache::default);
    let mut cache = window.user_data().get::<Cache>()?.borrow_mut();
    // 픽셀 단위로 그려서 (흐리지 않게) 논리 크기에 맞춰 붙인다
    let (pw, ph) = ((geo.size.w as f64 * scale.x).round(), (TITLE_H as f64 * scale.x).round());
    if cache.as_ref().map(|(l, _)| l) != Some(&look) {
        *cache = Some((look.clone(), raster(&svg(&look), pw as u32, ph as u32)?));
    }

    let loc = Point::<f64, Logical>::from((geo.loc.x as f64, (geo.loc.y - TITLE_H) as f64 + shown.offset as f64)).to_physical(scale);
    let src = Rectangle::from_size((pw, ph).into());
    let size = (geo.size.w, TITLE_H).into();
    MemoryRenderBufferRenderElement::from_buffer(renderer, loc, &cache.as_ref()?.1, Some(shown.alpha), Some(src), Some(size), Kind::Unspecified).ok()
}

fn svg(l: &Look) -> String {
    let (w, h) = (l.width as f64, TITLE_H as f64);
    let p = l.mode.palette();
    // 창 본문과 같은 색 (`.window` 배경) — 포커스는 제목 색과 신호등으로 구분
    let bg = p.surface_1.css();
    let fg = if l.focused { p.on_surface } else { p.on_surface_variant }.css();
    let buttons: String = layout(l.side, l.width).iter().map(|&(b, x, bw)| button(l, b, x as f64, bw as f64, &fg)).collect();
    // 제목은 버튼과 겹치지 않을 만큼만
    let max_chars = ((w - 170.0) / 7.5).max(0.0) as usize;
    let mut title: String = l.title.chars().take(max_chars).collect();
    if title.len() < l.title.len() {
        title.push('…');
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" stroke-linecap="round" stroke-linejoin="round">
<defs><clipPath id="bar"><path d="M0 {h} V{RADIUS} Q0 0 {RADIUS} 0 H{} Q{w} 0 {w} {RADIUS} V{h} Z"/></clipPath></defs>
<g clip-path="url(#bar)"><rect width="{w}" height="{h}" fill="{bg}"/>{buttons}</g>
<text x="{}" y="{}" text-anchor="middle" font-family="sans-serif" font-size="13" font-weight="600" fill="{fg}">{}</text></svg>"#,
        w - RADIUS,
        w / 2.0,
        h / 2.0 + 4.5,
        escape(&title)
    )
}

fn button(l: &Look, b: Button, x: f64, bw: f64, fg: &str) -> String {
    let (cx, cy) = (x + bw / 2.0, TITLE_H as f64 / 2.0);
    let shape = match b {
        Button::Close => Glyph::Close,
        Button::Minimize => Glyph::Minimize,
        Button::Maximize if l.side == ButtonSide::Left => Glyph::Maximize,
        Button::Maximize => Glyph::Square,
    };
    match l.side {
        // macOS: 신호등 원. 버튼 묶음에 마우스를 올리면 글리프가 보인다
        ButtonSide::Left => {
            let group_hover = matches!(l.hover, Some(Hit::Button(_)));
            let color = match b {
                _ if !l.focused && !group_hover => l.mode.palette().surface_4,
                Button::Close => color::CLOSE,
                Button::Minimize => color::MINIMIZE,
                Button::Maximize => color::MAXIMIZE,
            };
            let g = if group_hover { glyph(shape, cx, cy, 5.0, "rgba(0,0,0,0.6)") } else { String::new() };
            format!(r#"<circle cx="{cx}" cy="{cy}" r="{}" fill="{}"/>{g}"#, LIGHT / 2.0, color.css())
        }
        // Windows: 넓은 사각 버튼, 호버 시 배경 (닫기는 빨강)
        ButtonSide::Right => {
            let hovered = l.hover == Some(Hit::Button(b));
            let (hover_bg, color) = match b {
                Button::Close if hovered => ("#e81123".to_string(), "white"),
                _ => (l.mode.palette().hover.css(), fg),
            };
            let bg = if hovered { format!(r#"<rect x="{x}" width="{bw}" height="{}" fill="{hover_bg}"/>"#, TITLE_H) } else { String::new() };
            bg + &glyph(shape, cx, cy, 9.0, color)
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// 시스템 글꼴 (한 번만 읽음)
fn fonts() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts(); // 다른 문자(이모지, 한자 ...) 대비
        for data in seon_theme::font::FILES {
            db.load_font_data(data.to_vec());
        }
        db.set_sans_serif_family(seon_theme::font::FAMILY);
        Arc::new(db)
    })
    .clone()
}

pub fn raster(svg: &str, w: u32, h: u32) -> Option<MemoryRenderBuffer> {
    let opt = usvg::Options { fontdb: fonts(), ..Default::default() };
    let tree = usvg::Tree::from_str(svg, &opt).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    let size = tree.size();
    resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
    // tiny-skia: RGBA (premultiplied) = DRM Abgr8888
    Some(MemoryRenderBuffer::from_slice(pixmap.data(), Fourcc::Abgr8888, (w as i32, h as i32), 1, Transform::Normal, None))
}
