//! SVG 아이콘. iced 의 svg 위젯은 resvg 결과(premultiplied)에 알파를 한 번 더 곱해서
//! 반투명한 선(꺼진 막대, 테두리 등)이 어둡게 나온다. 그래서 여기서 직접 그려 보통 알파로 바꿔 넘긴다.
//! 같은 SVG 는 한 번만 그린다 (캐시).

use std::cell::RefCell;
use std::collections::HashMap;

use iced::advanced::image::{Image as Picture, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{mouse, renderer};
use iced::widget::image::{Handle, Image};
use iced::{Color, Element, Length, Rectangle, Size, Theme};
use resvg::{tiny_skia, usvg};

/// 두 배로 그려 둔다: 2배 화면에서는 그대로, 1배에서는 2×2 픽셀 평균이 되어 둘 다 또렷하다
const OVERSAMPLE: f32 = 2.0;

thread_local! {
    static CACHE: RefCell<HashMap<(String, u32, u32), Handle>> = RefCell::new(HashMap::new());
}

/// SVG 소스 → 아이콘 (논리 크기 w × h)
pub fn icon(source: &str, w: f32, h: f32) -> Image<Handle> {
    Image::new(cached(source, w, h)).width(w).height(h)
}

fn cached(source: &str, w: f32, h: f32) -> Handle {
    let (pw, ph) = ((w * OVERSAMPLE).round() as u32, (h * OVERSAMPLE).round() as u32);
    CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        // 색이 바뀌는 동안 만든 그림이 끝없이 쌓이지 않게
        if cache.len() > 256 {
            cache.clear();
        }
        cache.entry((source.to_owned(), pw, ph)).or_insert_with(|| rasterize(source, pw, ph)).clone()
    })
}

fn rasterize(source: &str, w: u32, h: u32) -> Handle {
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1)).unwrap();
    if let Ok(tree) = usvg::Tree::from_str(source, &usvg::Options::default()) {
        let size = tree.size();
        resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
    }
    // premultiplied → 보통 알파
    let rgba = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Handle::from_rgba(w.max(1), h.max(1), rgba.collect::<Vec<u8>>())
}

/// 둘러싼 글자색을 따라가는 아이콘 (버튼 안에서 켜짐·꺼짐 색이 부드럽게 바뀔 때).
/// 소스는 흰 잉크(`rgb(255,255,255)`, `rgba(255,255,255,a)`)로 그린 SVG
pub fn glyph<'a, M: 'a>(source: String, w: f32, h: f32) -> Element<'a, M> {
    Element::new(Glyph { source, size: Size::new(w, h) })
}

struct Glyph {
    source: String,
    size: Size,
}

impl<M> Widget<M, Theme, iced::Renderer> for Glyph {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(self.size)
    }

    fn draw(&self, _: &Tree, r: &mut iced::Renderer, _: &Theme, style: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let Color { r: red, g, b, a } = style.text_color;
        let byte = |v: f32| (v * 255.0).round() as u8;
        let source = self.source.replace("255,255,255", &format!("{},{},{}", byte(red), byte(g), byte(b)));
        let handle = cached(&source, self.size.width, self.size.height);
        r.draw_image(Picture::new(handle).opacity(a), layout.bounds(), *viewport);
    }
}
