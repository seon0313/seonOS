//! 세그먼트: 여러 선택지 중 하나 (`.segmented`). 알약 안의 알약, 고르면 안쪽 알약이 그 칸으로 미끄러진다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::widget::{row, text};
use iced::{border, font, window, Background, Color, Element, Event, Length, Rectangle, Size, Theme};

use crate::motion::{self, Glide, Tween};
use crate::{color, mix, over, radius, surface, swap};

/// options: (이름, 선택됨, 눌렀을 때 메시지)
pub fn segmented<'a, M: Clone + 'a>(options: impl IntoIterator<Item = (String, bool, M)>) -> Element<'a, M> {
    build(options, Length::Shrink, PADDING, None)
}

/// 폭을 꽉 채우고 칸을 똑같이 나눈다
pub fn segmented_wide<'a, M: Clone + 'a>(options: impl IntoIterator<Item = (String, bool, M)>) -> Element<'a, M> {
    build(options, Length::Fill, PADDING, None)
}

/// 반투명한 창 위에: 바탕의 색과 칸의 좌우 여백을 따로 준다
pub fn segmented_on<'a, M: Clone + 'a>(options: impl IntoIterator<Item = (String, bool, M)>, padding: f32, track: fn() -> Color) -> Element<'a, M> {
    build(options, Length::Shrink, padding, Some(track))
}

const PADDING: f32 = 14.0;

fn build<'a, M: Clone + 'a>(options: impl IntoIterator<Item = (String, bool, M)>, width: Length, padding: f32, track: Option<fn() -> Color>) -> Element<'a, M> {
    let mut selected = None;
    let items = options.into_iter().enumerate().map(|(i, (label, on, msg))| {
        if on {
            selected = Some(i);
        }
        let label = swap((label, on), |(label, on)| {
            let weight = if *on { font::Weight::Semibold } else { font::Weight::Medium };
            text(label.clone()).size(seon_theme::font::BODY).font(seon_theme::font::weight(weight)).into()
        })
        .center();
        surface(label, |p, s| {
            let fg = mix(color(p.on_surface_variant), color(p.on_primary_container), s.on);
            crate::Look::new(over(Color::TRANSPARENT, p.hover, s.hover * (1.0 - s.on)), fg).radius(radius::FULL)
        })
        .selected(on)
        .on_press(msg)
        .padding([0.0, padding])
        .height(26)
        .width(width)
        .center_x()
        .into()
    });
    let content = row(items.collect::<Vec<_>>()).spacing(2).padding(3).into();
    Element::new(Segments { content, selected, track })
}

/// 바탕 알약과 고른 칸의 알약을 칸들 밑에 그린다
struct Segments<'a, M> {
    content: Element<'a, M>,
    selected: Option<usize>,
    track: Option<fn() -> Color>,
}

struct State {
    /// 알약이 놓인 칸. 고른 것이 없어지면 그 자리에서 사라진다
    at: Option<usize>,
    shown: Tween,
    x: Glide,
    width: Glide,
}

impl<M> Segments<'_, M> {
    fn cell(layout: Layout<'_>, i: usize) -> Rectangle {
        layout.children().next().unwrap().child(i).bounds()
    }
}

impl<M> Widget<M, Theme, iced::Renderer> for Segments<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            at: self.selected,
            shown: Tween::new(self.selected.is_some(), motion::TOGGLE),
            x: Glide::default(),
            width: Glide::default(),
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], r, limits);
        layout::Node::with_children(content.size(), vec![content])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &iced::Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout.children().next().unwrap(), r, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let now = Instant::now();
            let state = tree.state.downcast_mut::<State>();
            let cells = layout.children().next().unwrap().children().count();
            if let (Some(old), Some(new)) = (state.at.filter(|&i| i < cells), self.selected) {
                if old != new {
                    let (from, to) = (Self::cell(layout, old), Self::cell(layout, new));
                    let (x, width) = (from.x + state.x.get(now), from.width + state.width.get(now));
                    state.x.from(x, to.x, motion::TOGGLE, now);
                    state.width.from(width, to.width, motion::TOGGLE, now);
                }
            }
            state.at = self.selected.or(state.at).filter(|&i| i < cells);
            state.shown.set(self.selected.is_some(), now);
            if state.x.busy(now) || state.width.busy(now) || state.shown.busy(now) {
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout.children().next().unwrap(), cursor, r, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let now = Instant::now();
        let state = tree.state.downcast_ref::<State>();
        let p = crate::palette(theme);
        let mut pill = |bounds, c| r.fill_quad(renderer::Quad { bounds, border: border::rounded(radius::FULL), ..Default::default() }, Background::Color(c));
        pill(layout.bounds(), self.track.map_or(color(p.surface_3), |track| track()));
        if let Some(i) = state.at {
            let cell = Self::cell(layout, i);
            let bounds = Rectangle { x: cell.x + state.x.get(now), width: cell.width + state.width.get(now), ..cell };
            pill(bounds, crate::alpha(color(p.primary_container), state.shown.get(now)));
        }
        self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.children().next().unwrap(), cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().unwrap(), cursor, viewport, r)
    }
}
