//! 슬라이더 (`.slider`, Material 3): 트랙 6px + 채움 + 세로 막대 손잡이(4×20).
//! 손잡이는 채움 끝에서 3px 떨어져 있고, 누르면 가늘어진다.
//! 끄는 동안은 손을 바로 따라가고, 다른 곳을 누르거나 밖에서 값이 바뀌면 (소리 키, 음소거) 거기까지 미끄러진다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::text::{Renderer as _, Text, Wrapping};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{alignment, font, Background, Border, Element, Event, Length, Point, Rectangle, Size, Theme};

use crate::motion::{self, Glide, Tween};
use crate::{color, over};

const H: f32 = 24.0;

pub struct Slider<'a, M> {
    value: f32,
    on_change: Box<dyn Fn(f32) -> M + 'a>,
    width: Length,
    percent: bool,
}

/// 숫자 칸의 폭과 트랙 사이 간격
const PERCENT: f32 = 40.0;
const PERCENT_GAP: f32 = 8.0;

/// value: 0.0 ~ 1.0
pub fn slider<'a, M>(value: f32, on_change: impl Fn(f32) -> M + 'a) -> Slider<'a, M> {
    Slider { value: value.clamp(0.0, 1.0), on_change: Box::new(on_change), width: Length::Fixed(160.0), percent: false }
}

impl<'a, M> Slider<'a, M> {
    pub fn width(mut self, w: impl Into<Length>) -> Self {
        self.width = w.into();
        self
    }

    /// 오른쪽에 "40%" 를 함께 보인다 (손잡이와 같이 움직인다)
    pub fn percent(self) -> Self {
        Self { percent: true, ..self }
    }

    /// 트랙 자리
    fn track(&self, b: Rectangle) -> Rectangle {
        Rectangle { width: if self.percent { b.width - PERCENT - PERCENT_GAP } else { b.width }, ..b }
    }
}

struct State {
    dragging: bool,
    /// 막 눌렀다: 다음에 바뀌는 값까지는 미끄러진다
    jump: bool,
    /// 마지막으로 받은 값
    value: f32,
    glide: Glide,
    hover: Tween,
    press: Tween,
}

impl<'a, M> Widget<M, Theme, iced::Renderer> for Slider<'a, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { dragging: false, jump: false, value: self.value, glide: Glide::default(), hover: Tween::new(false, motion::HOVER), press: Tween::new(false, motion::HOVER) })
    }
    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.value != self.value {
            let now = Instant::now();
            let shown = state.value + state.glide.get(now);
            match (state.dragging, std::mem::take(&mut state.jump)) {
                (true, false) => {}
                (true, true) => state.glide.from(shown, self.value, motion::HOVER, now),
                (false, _) => state.glide.from(shown, self.value, motion::TOGGLE, now),
            }
            state.value = self.value;
        }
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
        let b = self.track(layout.bounds());
        let value_at = |x: f32| ((x - b.x) / b.width).clamp(0.0, 1.0);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(b) {
                    (state.dragging, state.jump) = (true, true);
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
        if state.hover.busy(now) || state.press.busy(now) || state.glide.busy(now) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let p = crate::palette(theme);
        let b = self.track(layout.bounds());
        let value = (self.value + s.glide.get(now)).clamp(0.0, 1.0);
        let bar = |x: f32, w: f32| Rectangle { x, y: b.y + 9.0, width: w.max(0.0), height: 6.0 };
        let rounded = |r: f32| Border { radius: r.into(), ..Default::default() };

        r.fill_quad(renderer::Quad { bounds: bar(b.x, b.width), border: rounded(3.0), ..Default::default() }, Background::Color(color(p.secondary_container)));
        let end = b.width * value;
        r.fill_quad(renderer::Quad { bounds: bar(b.x, end), border: rounded(3.0), ..Default::default() }, Background::Color(color(p.primary)));

        // 손잡이: 4px, 누르면 2px. 호버하면 살짝 밝게
        let w = 4.0 - 2.0 * s.press.get(now);
        let thumb = Rectangle { x: b.x + end + 3.0 + (4.0 - w) / 2.0, y: b.y + 2.0, width: w, height: 20.0 };
        let fill = over(color(p.primary), p.hover, s.hover.get(now));
        r.fill_quad(renderer::Quad { bounds: thumb, border: rounded(w / 2.0), ..Default::default() }, Background::Color(fill));

        if self.percent {
            let label = Text {
                content: format!("{}%", (value * 100.0).round()),
                bounds: Size::new(PERCENT, H),
                size: 12.0.into(),
                line_height: Default::default(),
                font: seon_theme::font::weight(font::Weight::Medium),
                align_x: iced::advanced::text::Alignment::Right,
                align_y: alignment::Vertical::Center,
                shaping: Default::default(),
                wrapping: Wrapping::None,
            };
            let all = layout.bounds();
            r.fill_text(label, Point::new(all.x + all.width, all.center_y()), color(p.on_surface_variant), *viewport);
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &iced::Renderer) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        if s.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(self.track(layout.bounds())) {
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
