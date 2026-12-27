//! SVG 아이콘. iced 의 svg 위젯은 resvg 결과(premultiplied)에 알파를 한 번 더 곱해서
//! 반투명한 선(꺼진 막대, 테두리 등)이 어둡게 나온다. 그래서 여기서 직접 그려 보통 알파로 바꿔 넘긴다.
//! 같은 SVG 는 한 번만 그린다 (캐시).

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use iced::advanced::image::{Image as Picture, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::widget::image::{Handle, Image};
use iced::{window, Color, Element, Event, Length, Rectangle, Size, Theme};
use resvg::{tiny_skia, usvg};

use crate::motion::Eased;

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
    gauge(0.0, move |_| source.clone(), w, h)
}

/// 값을 보여주는 아이콘 (신호 세기, 배터리, 소리). 값이 바뀌면 사이 모습을 지나간다
pub fn gauge<'a, M: 'a>(value: f32, source: impl Fn(f32) -> String + 'a, w: f32, h: f32) -> Element<'a, M> {
    Element::new(Gauge { value, source, size: Size::new(w, h) })
}

/// 흰 잉크의 SVG 를 이 색으로
pub(crate) fn paint(source: &str, r: &mut iced::Renderer, ink: Color, at: Rectangle, viewport: &Rectangle) {
    let byte = |v: f32| (v * 255.0).round() as u8;
    let source = source.replace("255,255,255", &format!("{},{},{}", byte(ink.r), byte(ink.g), byte(ink.b)));
    r.draw_image(Picture::new(cached(&source, at.width, at.height)).opacity(ink.a), at, *viewport);
}

struct Gauge<F> {
    value: f32,
    source: F,
    size: Size,
}

impl<M, F: Fn(f32) -> String> Widget<M, Theme, iced::Renderer> for Gauge<F> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Eased>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Eased::new(self.value))
    }

    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<Eased>().set(self.value, Instant::now());
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(self.size)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) && tree.state.downcast_ref::<Eased>().busy(Instant::now()) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, _: &Theme, style: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let source = (self.source)(tree.state.downcast_ref::<Eased>().get(Instant::now()));
        paint(&source, r, style.text_color, layout.bounds(), viewport);
    }
}
