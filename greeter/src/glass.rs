//! 비밀번호 칸의 바탕: 배경이 흐리게 비치는 알약. 블러는 컴포지터가 그리고, 여기서는 옅은 색과 테두리만.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{Background, Border, Color, Element, Event, Length, Rectangle, Size, Theme};
use seon_ipc::{client, Plate, Rect, Shade, Shape};
use seon_theme::{login, Rgba};
use seon_ui::{color, motion};

use crate::{part, LAYER};

/// 테두리: 칸 바깥으로 이만큼
const RING: f32 = 2.0;

pub struct Glass<'a, M> {
    pub content: Element<'a, M>,
    pub tint: Rgba,
    /// 키보드를 받고 있다
    pub ring: bool,
}

impl<M> Widget<M, Theme, iced::Renderer> for Glass<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(login::FIELD_WIDTH), Length::Fixed(login::FIELD_HEIGHT))
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        let size = Size::new(login::FIELD_WIDTH, login::FIELD_HEIGHT);
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], r, &layout::Limits::new(Size::ZERO, size));
        layout::Node::with_children(size, vec![content])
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
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout.children().next().unwrap(), cursor, r, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let (b, by, alpha) = (layout.bounds(), part::moved(), motion::opacity());
        let radius = b.height / 2.0;
        let rect = Rect::new(b.x + by.x, b.y + by.y, b.width, b.height);
        // 마우스는 화면 전체가 받는다 (이름 누르기)
        let all = Rect::new(0.0, 0.0, 1e5, 1e5);
        client::set_shape(LAYER, Shape { input: vec![all], plates: vec![Plate { rect, radius, shade: Shade::None, lift: 0.0, alpha }] });

        let tint = Background::Color(color(self.tint.faded(alpha)));
        r.fill_quad(renderer::Quad { bounds: b, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }, tint);
        if self.ring {
            let border = Border { radius: (radius + RING).into(), width: RING, color: color(login::RING.faded(alpha)) };
            r.fill_quad(renderer::Quad { bounds: b.expand(RING), border, ..Default::default() }, Background::Color(Color::TRANSPARENT));
        }
        self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.children().next().unwrap(), cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().unwrap(), cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Glass<'a, M>> for Element<'a, M> {
    fn from(g: Glass<'a, M>) -> Self {
        Element::new(g)
    }
}
