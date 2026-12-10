//! 슬라이더 (`.slider`, Material 3): 트랙 6px + 채움 + 세로 막대 손잡이(4×20).
//! 손잡이는 채움 끝에서 3px 떨어져 있고, 누르면 가늘어진다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{Background, Border, Element, Event, Length, Rectangle, Size, Theme};

use crate::motion::{self, Tween};
use crate::{color, over};

const H: f32 = 24.0;

pub struct Slider<'a, M> {
    value: f32,
    on_change: Box<dyn Fn(f32) -> M + 'a>,
    width: Length,
}

/// value: 0.0 ~ 1.0
pub fn slider<'a, M>(value: f32, on_change: impl Fn(f32) -> M + 'a) -> Slider<'a, M> {
    Slider { value: value.clamp(0.0, 1.0), on_change: Box::new(on_change), width: Length::Fixed(160.0) }
}

impl<'a, M> Slider<'a, M> {
    pub fn width(mut self, w: impl Into<Length>) -> Self {
        self.width = w.into();
        self
    }
}

struct State {
    dragging: bool,
    hover: Tween,
    press: Tween,
}

impl<'a, M> Widget<M, Theme, iced::Renderer> for Slider<'a, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { dragging: false, hover: Tween::new(false, motion::HOVER), press: Tween::new(false, motion::HOVER) })
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Fixed(H))
    }
    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, H, Size::new(160.0, H)))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        let value_at = |x: f32| ((x - b.x) / b.width).clamp(0.0, 1.0);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(b) {
                    state.dragging = true;
                    shell.publish((self.on_change)(value_at(pos.x)));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                shell.publish((self.on_change)(value_at(position.x)));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                shell.capture_event();
            }
            _ => {}
        }
        let now = Instant::now();
        state.hover.set(cursor.is_over(b), now);
        state.press.set(state.dragging, now);
        if state.hover.busy(now) || state.press.busy(now) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let p = crate::palette(theme);
        let b = layout.bounds();
        let bar = |x: f32, w: f32| Rectangle { x, y: b.y + 9.0, width: w.max(0.0), height: 6.0 };
        let rounded = |r: f32| Border { radius: r.into(), ..Default::default() };

        r.fill_quad(renderer::Quad { bounds: bar(b.x, b.width), border: rounded(3.0), ..Default::default() }, Background::Color(color(p.secondary_container)));
        let end = b.width * self.value;
        r.fill_quad(renderer::Quad { bounds: bar(b.x, end), border: rounded(3.0), ..Default::default() }, Background::Color(color(p.primary)));

        // 손잡이: 4px, 누르면 2px. 호버하면 살짝 밝게
        let w = 4.0 - 2.0 * s.press.get(now);
        let thumb = Rectangle { x: b.x + end + 3.0 + (4.0 - w) / 2.0, y: b.y + 2.0, width: w, height: 20.0 };
        let fill = over(color(p.primary), p.hover, s.hover.get(now));
        r.fill_quad(renderer::Quad { bounds: thumb, border: rounded(w / 2.0), ..Default::default() }, Background::Color(fill));
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &iced::Renderer) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        if s.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}

impl<'a, M: 'a> From<Slider<'a, M>> for Element<'a, M> {
    fn from(s: Slider<'a, M>) -> Self {
        Element::new(s)
    }
}
