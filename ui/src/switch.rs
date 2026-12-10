//! 스위치 (`.switch`): 40×24. 꺼짐 = 테두리 + 작은 손잡이(12), 켜짐 = 강조 색 + 큰 손잡이(18).
//! 켜고 끌 때 손잡이가 미끄러지며 커지고, 누르는 동안은 조금 더 커진다 (Material 3).

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Background, Border, Color, Element, Event, Length, Rectangle, Size, Theme};

use crate::motion::{self, Tween};
use crate::{color, mix, over};

const W: f32 = 40.0;
const H: f32 = 24.0;

pub struct Switch<'a, M> {
    on: bool,
    on_toggle: Box<dyn Fn(bool) -> M + 'a>,
}

pub fn switch<'a, M>(on: bool, on_toggle: impl Fn(bool) -> M + 'a) -> Switch<'a, M> {
    Switch { on, on_toggle: Box::new(on_toggle) }
}

struct State {
    on: Tween,
    hover: Tween,
    press: Tween,
    pressed: bool,
}

impl<'a, M> Widget<M, Theme, iced::Renderer> for Switch<'a, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            on: Tween::new(self.on, motion::TOGGLE),
            hover: Tween::new(false, motion::HOVER),
            press: Tween::new(false, motion::HOVER),
            pressed: false,
        })
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(W), Length::Fixed(H))
    }
    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(W, H))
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
        let now = Instant::now();
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if over {
                    shell.publish((self.on_toggle)(!self.on));
                }
                shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(_)) => {}
            _ => {}
        }
        state.on.set(self.on, now);
        state.hover.set(over, now);
        state.press.set(state.pressed, now);
        if state.on.busy(now) || state.hover.busy(now) || state.press.busy(now) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let (on, hover, press) = (s.on.get(now), s.hover.get(now), s.press.get(now));
        let p = crate::palette(theme);
        let b = layout.bounds();

        // 트랙: 꺼짐 surface_4 + 1.5px 테두리 → 켜짐 primary
        let track = over(mix(color(p.surface_4), color(p.primary), on), p.hover, hover);
        let border = Border { radius: (H / 2.0).into(), width: 1.5 * (1.0 - on), color: color(p.outline) };
        r.fill_quad(renderer::Quad { bounds: b, border, ..Default::default() }, Background::Color(track));

        // 손잡이: 지름 12 → 18 (누르면 +4), 중심 x 12 → 28
        let d = 12.0 + 6.0 * on + 4.0 * press;
        let cx = b.x + 12.0 + 16.0 * on;
        let cy = b.y + H / 2.0;
        let thumb = Rectangle { x: cx - d / 2.0, y: cy - d / 2.0, width: d, height: d };
        let fill: Color = mix(color(p.outline), color(p.on_primary), on);
        r.fill_quad(renderer::Quad { bounds: thumb, border: Border { radius: (d / 2.0).into(), ..Default::default() }, ..Default::default() }, Background::Color(fill));
    }

    fn mouse_interaction(&self, _: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &iced::Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

impl<'a, M: 'a> From<Switch<'a, M>> for Element<'a, M> {
    fn from(s: Switch<'a, M>) -> Self {
        Element::new(s)
    }
}
