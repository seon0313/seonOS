//! 스크롤 목록의 틀: 높이를 `max` 까지만. `max` 가 바뀌면 그만큼 천천히 넓어지거나 좁아진다 (스크롤 목록에 비밀번호 칸이 펴질 때 등).
//! 커서가 올라온 정도도 알려줘서 (`hover`), 스크롤 막대가 부드럽게 나타나고 사라지게 한다.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Element, Event, Length, Rectangle, Size, Theme};

use crate::motion::{self, Eased, Tween};

pub struct Cap<'a, M> {
    content: Element<'a, M>,
    max: f32,
    hover: Option<Rc<Cell<f32>>>,
}

pub fn cap<'a, M>(content: impl Into<Element<'a, M>>, max: f32) -> Cap<'a, M> {
    Cap { content: content.into(), max, hover: None }
}

impl<M> Cap<'_, M> {
    /// 그리기 직전에 커서가 올라온 정도(0~1)를 여기에 적는다. 안의 스타일 함수가 읽는다
    pub fn hover(self, hover: Rc<Cell<f32>>) -> Self {
        Self { hover: Some(hover), ..self }
    }
}

struct State {
    max: Eased,
    laid: f32,
    hover: Tween,
}

impl<M> Widget<M, Theme, iced::Renderer> for Cap<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { max: Eased::new(self.max), laid: self.max, hover: Tween::new(false, motion::HOVER) })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<State>().max.set(self.max, Instant::now());
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        state.laid = state.max.get(Instant::now());
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], r, &limits.max_height(state.laid));
        layout::Node::with_children(content.size(), vec![content])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &iced::Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout.child(0), r, operation);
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
            let (state, now) = (tree.state.downcast_mut::<State>(), Instant::now());
            state.hover.set(cursor.is_over(layout.bounds()), now);
            if state.hover.busy(now) {
                shell.request_redraw();
            }
            if state.laid != state.max.get(now) {
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout.child(0), cursor, r, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        if let Some(hover) = &self.hover {
            hover.set(tree.state.downcast_ref::<State>().hover.get(Instant::now()));
        }
        self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.child(0), cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.child(0), cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Cap<'a, M>> for Element<'a, M> {
    fn from(s: Cap<'a, M>) -> Self {
        Element::new(s)
    }
}
