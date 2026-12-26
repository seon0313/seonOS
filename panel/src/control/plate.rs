//! 제어센터의 바탕 판. 내용 크기에 딱 맞고, 그리기 직전에 자기 자리를 컴포지터에 알린다 (블러, 그림자, 마우스를 받는 곳).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Background, Border, Element, Event, Length, Rectangle, Size, Theme, Vector};
use seon_ipc::{client, Plate as Glass, Rect, Shade, Shape};
use seon_theme::control::RADIUS;
use seon_ui::color;

type Renderer = iced::Renderer;

pub struct Plate<'a, M> {
    pub content: Element<'a, M>,
    /// 뒤 블러가 켜져 있나 (꺼져 있으면 거의 불투명하게)
    pub blur: bool,
}

impl<M> Widget<M, Theme, Renderer> for Plate<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(content.size(), vec![content])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout.children().next().unwrap(), renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let b = layout.bounds();
            let rect = Rect::new(b.x, b.y, b.width, b.height);
            client::set_shape(super::LAYER, Shape { input: vec![rect], plates: vec![Glass { rect, radius: RADIUS, shade: Shade::Float }] });
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout.children().next().unwrap(), cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let p = seon_ui::palette(theme);
        let material = if self.blur { p.material_strong } else { p.material_solid };
        let border = Border { radius: RADIUS.into(), width: 1.0, color: seon_ui::edge(material, p) };
        r.fill_quad(renderer::Quad { bounds: layout.bounds(), border, ..Default::default() }, Background::Color(color(material)));
        self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.children().next().unwrap(), cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().unwrap(), cursor, viewport, renderer)
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout.children().next().unwrap(), renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Plate<'a, M>> for Element<'a, M> {
    fn from(plate: Plate<'a, M>) -> Self {
        Element::new(plate)
    }
}
