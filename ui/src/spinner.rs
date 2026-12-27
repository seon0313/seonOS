//! 기다리는 동안 도는 고리. 둘러싼 글자색을 따라간다. 애니메이션을 끄면 멈춰 있다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Element, Event, Length, Rectangle, Size, Theme};

use crate::{icon::paint, motion};

/// 한 바퀴 (밀리초)
const TURN: u128 = 800;

/// `source` = 돈 정도(0..1) → SVG (흰 잉크)
pub fn spinner<'a, M: 'a>(source: fn(f32) -> String, size: f32) -> Element<'a, M> {
    Element::new(Spinner { source, size })
}

struct Spinner {
    source: fn(f32) -> String,
    size: f32,
}

impl<M> Widget<M, Theme, iced::Renderer> for Spinner {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Instant>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Instant::now())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if motion::enabled() && matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, _: &Theme, style: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let since = tree.state.downcast_ref::<Instant>().elapsed().as_millis();
        let turn = if motion::enabled() { (since % TURN) as f32 / TURN as f32 } else { 0.0 };
        paint(&(self.source)(turn), r, style.text_color, layout.bounds(), viewport);
    }
}
