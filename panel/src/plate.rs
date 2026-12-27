//! 제어센터와 확인 창의 바탕 판. 내용 크기에 딱 맞고, 그릴 때마다 자기 자리를 컴포지터에 알린다 (블러, 그림자, 마우스를 받는 곳).
//! 그래서 안의 내용이 접히고 펴지면 판과 블러가 같은 프레임에 따라온다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Background, Border, Element, Event, Length, Rectangle, Size, Theme, Vector};
use seon_ipc::{client, Plate as Glass, Rect, Shade, Shape};
use seon_ui::color;
use seon_ui::motion::{self, Tween};

type Renderer = iced::Renderer;

pub struct Plate<'a, M> {
    pub content: Element<'a, M>,
    /// 이 판이 있는 레이어 표면의 이름
    pub layer: &'static str,
    pub radius: f32,
    /// 뒤 블러가 켜져 있나 (꺼져 있으면 거의 불투명하게)
    pub blur: bool,
}

impl<M> Widget<M, Theme, Renderer> for Plate<'_, M> {
    // 상태는 블러를 켜고 끄는 동안의 사이 재질
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Tween>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Tween::new(self.blur, motion::TOGGLE))
    }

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
            let (glass, now) = (tree.state.downcast_mut::<Tween>(), Instant::now());
            glass.set(self.blur, now);
            if glass.busy(now) || motion::mode_busy(now) {
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout.children().next().unwrap(), cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let b = layout.bounds();
        let rect = Rect::new(b.x, b.y, b.width, b.height);
        client::set_shape(self.layer, Shape { input: vec![rect], plates: vec![Glass { rect, radius: self.radius, shade: Shade::Float, lift: 0.0, alpha: 1.0 }] });

        let p = seon_ui::palette(theme);
        let material = p.material_solid.mix(p.material_strong, tree.state.downcast_ref::<Tween>().get(Instant::now()));
        let border = Border { radius: self.radius.into(), width: 1.0, color: seon_ui::edge(material, &p) };
        r.fill_quad(renderer::Quad { bounds: b, border, ..Default::default() }, Background::Color(color(material)));
        let style = renderer::Style { text_color: color(p.on_surface) };
        self.content.as_widget().draw(&tree.children[0], r, theme, &style, layout.children().next().unwrap(), cursor, viewport);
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
