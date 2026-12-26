//! 접었다 펴기: 내용이 자리를 넓히며 나타나고, 좁히며 사라진다. 처음 만들어질 때는 움직이지 않는다.
//! 접혀 있는 동안은 자리도 없고 누를 수도 없다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Rectangle, Size, Theme};

use crate::motion::{self, Tween};

pub struct Reveal<'a, M> {
    content: Element<'a, M>,
    open: bool,
    /// 세로로 펴기 (아니면 가로로)
    down: bool,
}

/// 아래로 펴지는 것 (비밀번호 칸, 카드)
pub fn reveal<'a, M>(content: impl Into<Element<'a, M>>, open: bool) -> Reveal<'a, M> {
    Reveal { content: content.into(), open, down: true }
}

/// 오른쪽으로 펴지는 것 (줄 끝의 체크 표시)
pub fn unroll<'a, M>(content: impl Into<Element<'a, M>>, open: bool) -> Reveal<'a, M> {
    Reveal { content: content.into(), open, down: false }
}

struct State {
    open: Tween,
    /// 마지막으로 자리를 잡은 때의 정도
    laid: f32,
}

impl<M> Widget<M, Theme, iced::Renderer> for Reveal<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { open: Tween::new(self.open, motion::TOGGLE), laid: 0.0 })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<State>().open.set(self.open, Instant::now());
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        let s = self.content.as_widget().size();
        if self.down { Size::new(s.width, Length::Shrink) } else { Size::new(Length::Shrink, s.height) }
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        state.laid = state.open.get(Instant::now());
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], r, limits);
        let s = content.size();
        let size = if self.down { Size::new(s.width, s.height * state.laid) } else { Size::new(s.width * state.laid, s.height) };
        layout::Node::with_children(size, vec![content])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &iced::Renderer, operation: &mut dyn Operation) {
        if self.open {
            self.content.as_widget_mut().operate(&mut tree.children[0], layout.children().next().unwrap(), r, operation);
        }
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
            let state = tree.state.downcast_ref::<State>();
            let now = Instant::now();
            if state.open.get(now) != state.laid || state.open.busy(now) {
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }
        if self.open {
            self.content.as_widget_mut().update(&mut tree.children[0], event, layout.children().next().unwrap(), cursor, r, clipboard, shell, viewport);
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let shown = tree.state.downcast_ref::<State>().laid;
        let draw = |r: &mut iced::Renderer, style: &renderer::Style, viewport: &Rectangle| {
            self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.children().next().unwrap(), cursor, viewport);
        };
        if shown >= 1.0 {
            draw(r, style, viewport);
        } else if let Some(clip) = layout.bounds().intersection(viewport).filter(|_| shown > 0.0) {
            r.with_layer(clip, |r| motion::faded(shown, style, |style| draw(r, style, &clip)));
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        if !self.open {
            return mouse::Interaction::default();
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().unwrap(), cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Reveal<'a, M>> for Element<'a, M> {
    fn from(s: Reveal<'a, M>) -> Self {
        Element::new(s)
    }
}
