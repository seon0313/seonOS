//! 상호작용 표면: 버튼·세그먼트·칩·메뉴 항목이 모두 이것 하나로 만들어진다.
//!
//! 표면은 호버/누름/선택 정도(0~1)를 애니메이션으로 들고 있고, 그릴 때마다 `look(팔레트, Phase)` 를
//! 불러서 배경·테두리·글자색을 정한다. 그래서 부품마다 "상태 → 모양" 함수만 쓰면 된다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow, Size, Theme, Vector};

use crate::motion::{self, Tween};
use crate::Palette;

/// 지금 상태. 모두 0 → 1 로 부드럽게 바뀐다
#[derive(Clone, Copy, Debug, Default)]
pub struct Phase {
    pub hover: f32,
    pub press: f32,
    /// 선택됨 / 켜짐
    pub on: f32,
    /// 누를 수 있음 (on_press 가 없으면 0, 비활성)
    pub enabled: f32,
}

/// 그릴 모양
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub background: Color,
    pub border: Border,
    pub text: Color,
    pub shadow: Shadow,
}

impl Look {
    pub fn new(background: Color, text: Color) -> Self {
        Self { background, border: Border::default(), text, shadow: Shadow::default() }
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.border.radius = r.into();
        self
    }
    pub fn outline(mut self, width: f32, color: Color) -> Self {
        self.border.width = width;
        self.border.color = color;
        self
    }
}

type LookFn<'a> = Box<dyn Fn(&Palette, Phase) -> Look + 'a>;

pub struct Surface<'a, M> {
    content: Element<'a, M>,
    look: LookFn<'a>,
    /// 누르면 보낼 메시지. 표면의 위치(화면 안 사각형)를 받아서 만든다
    on_press: Option<Box<dyn Fn(Rectangle) -> M + 'a>>,
    on: bool,
    /// 고르는 항목이면: 지금 골라져 있나, 마우스가 그 위에서 움직이면 보낼 메시지
    pick: Option<(bool, M)>,
    padding: Padding,
    width: Length,
    height: Length,
    center_x: bool,
}

pub fn surface<'a, M>(content: impl Into<Element<'a, M>>, look: impl Fn(&Palette, Phase) -> Look + 'a) -> Surface<'a, M> {
    Surface {
        content: content.into(),
        look: Box::new(look),
        on_press: None,
        on: false,
        pick: None,
        padding: Padding::ZERO,
        width: Length::Shrink,
        height: Length::Shrink,
        center_x: false,
    }
}

impl<'a, M> Surface<'a, M> {
    pub fn on_press(self, m: M) -> Self
    where
        M: Clone + 'a,
    {
        self.on_press_with(move |_| m.clone())
    }
    pub fn on_press_maybe(self, m: Option<M>) -> Self
    where
        M: Clone + 'a,
    {
        match m {
            Some(m) => self.on_press(m),
            None => Self { on_press: None, ..self },
        }
    }
    /// 누른 표면의 위치가 필요할 때 (예: 그 아래에 메뉴 띄우기)
    pub fn on_press_with(mut self, f: impl Fn(Rectangle) -> M + 'a) -> Self {
        self.on_press = Some(Box::new(f));
        self
    }
    /// 선택됨/켜짐 (바뀌면 부드럽게 전환)
    pub fn selected(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    /// 여럿 중 하나를 고르는 항목 (메뉴): 마우스가 아니라 `on` 을 따라 호버 모습이 된다.
    /// 마우스가 위에서 움직이면 `hover` 를 보낸다 → 키보드와 마우스가 같은 하나를 고른다
    pub fn pick(mut self, on: bool, hover: M) -> Self {
        self.pick = Some((on, hover));
        self
    }
    pub fn padding(mut self, p: impl Into<Padding>) -> Self {
        self.padding = p.into();
        self
    }
    pub fn width(mut self, w: impl Into<Length>) -> Self {
        self.width = w.into();
        self
    }
    pub fn height(mut self, h: impl Into<Length>) -> Self {
        self.height = h.into();
        self
    }
    /// 내용을 가로 가운데로
    pub fn center_x(mut self) -> Self {
        self.center_x = true;
        self
    }
}

struct State {
    hover: Tween,
    press: Tween,
    on: Tween,
    enabled: Tween,
    pressed: bool,
}

type R = iced::Renderer;

impl<'a, M: Clone + 'a> Widget<M, Theme, R> for Surface<'a, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            hover: Tween::new(self.pick.as_ref().is_some_and(|p| p.0), motion::HOVER),
            press: Tween::new(false, motion::HOVER),
            on: Tween::new(self.on, motion::TOGGLE),
            enabled: Tween::new(self.on_press.is_some(), motion::HOVER),
            pressed: false,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &layout::Limits) -> layout::Node {
        let limits = limits.width(self.width).height(self.height);
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &limits.shrink(self.padding).loose());
        let size = limits.resolve(self.width, self.height, content.size().expand(self.padding));
        let c = content.size();
        let x = if self.center_x { (size.width - c.width) / 2.0 } else { self.padding.left };
        // 세로는 항상 가운데 (높이를 고정해도 글자가 가운데 오게)
        let y = self.padding.top + ((size.height - (self.padding.top + self.padding.bottom) - c.height) / 2.0).max(0.0);
        layout::Node::with_children(size, vec![content.move_to(Point::new(x, y))])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |op| {
            self.content.as_widget_mut().operate(&mut tree.children[0], layout.children().next().unwrap(), renderer, op);
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let state = tree.state.downcast_mut::<State>();
        let now = Instant::now();
        let over = cursor.is_over(layout.bounds()) && self.on_press.is_some();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over && !shell.is_event_captured() => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if over {
                    if let Some(f) = &self.on_press {
                        shell.publish(f(layout.bounds()));
                    }
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if over => {
                if let Some((false, hover)) = &self.pick {
                    shell.publish(hover.clone());
                }
            }
            _ => {}
        }

        state.hover.set(self.pick.as_ref().map_or(over, |p| p.0), now);
        state.press.set(state.pressed && over, now);
        state.on.set(self.on, now);
        state.enabled.set(self.on_press.is_some(), now);
        // 색 모드가 넘어가는 동안은 화면의 모든 색이 바뀐다
        if [&state.hover, &state.press, &state.on, &state.enabled].iter().any(|t| t.busy(now)) || motion::mode_busy(now) {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let phase = Phase { hover: state.hover.get(now), press: state.press.get(now), on: state.on.get(now), enabled: state.enabled.get(now) };
        let look = (self.look)(&crate::palette(theme), phase);
        let bounds = layout.bounds();

        if look.background.a > 0.0 || look.border.width > 0.0 || look.shadow.color.a > 0.0 {
            renderer.fill_quad(
                renderer::Quad { bounds, border: look.border, shadow: look.shadow, snap: true },
                Background::Color(look.background),
            );
        }
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            &renderer::Style { text_color: look.text },
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &R) -> mouse::Interaction {
        if self.on_press.is_none() {
            return self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().unwrap(), cursor, viewport, r);
        }
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &R,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, R>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout.children().next().unwrap(), renderer, viewport, translation)
    }
}

impl<'a, M: Clone + 'a> From<Surface<'a, M>> for Element<'a, M> {
    fn from(s: Surface<'a, M>) -> Self {
        Element::new(s)
    }
}
