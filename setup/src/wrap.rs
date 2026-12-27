//! 내용 하나를 감싸서 움직이게 하는 것: 떠오르기(`rise`), 나타나고 사라지기(`show`), 크기 바꾸기(`zoom`).

use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Point, Rectangle, Size, Theme, Transformation, Vector};
use seon_anim::preset::ms;
use seon_anim::{Curve, Preset};
use seon_ui::motion::{self, Eased, Tween};

/// 아래에서 떠오르는 거리와 시간
const RISE: f32 = 12.0;
const RISING: Duration = ms(340);
const SHOW: Preset = Preset { duration: ms(180), curve: Curve::Linear };

#[derive(Clone, Copy)]
enum How {
    /// 이때부터 떠오른다 (None = 아직)
    Rise(Option<Instant>),
    Show(bool),
    /// 이 크기의 상자 가운데에, 이 배율로
    Zoom(Size, f32),
}

pub struct Wrap<'a, M> {
    content: Element<'a, M>,
    how: How,
}

/// `since` 에서 `wait` 만큼 지난 뒤 아래에서 떠오른다
pub fn rise<'a, M>(content: impl Into<Element<'a, M>>, since: Option<Instant>, wait: Duration) -> Wrap<'a, M> {
    Wrap { content: content.into(), how: How::Rise(since.map(|s| s + wait)) }
}

pub fn show<'a, M>(content: impl Into<Element<'a, M>>, shown: bool) -> Wrap<'a, M> {
    Wrap { content: content.into(), how: How::Show(shown) }
}

/// 내용은 제 크기대로 놓고, 그릴 때만 배율을 준다. 넘치면 자른다. 누를 수는 없다
pub fn zoom<'a, M>(content: impl Into<Element<'a, M>>, size: Size, scale: f32) -> Wrap<'a, M> {
    Wrap { content: content.into(), how: How::Zoom(size, scale) }
}

enum State {
    Plain,
    Show(Tween),
    Zoom(Eased),
}

impl How {
    /// 떠오른 정도, 아직 움직이나
    fn risen(at: Option<Instant>, now: Instant) -> (f32, bool) {
        let Some(at) = at else { return (0.0, false) };
        if !motion::enabled() {
            return (1.0, false);
        }
        let t = now.saturating_duration_since(at).as_secs_f64() / RISING.as_secs_f64();
        (Curve::Enter.apply(t.min(1.0)) as f32, t < 1.0)
    }
}

impl<M> Widget<M, Theme, iced::Renderer> for Wrap<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(match self.how {
            How::Rise(_) => State::Plain,
            How::Show(on) => State::Show(Tween::new(on, SHOW)),
            How::Zoom(_, k) => State::Zoom(Eased::new(k)),
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        let now = Instant::now();
        match (tree.state.downcast_mut::<State>(), self.how) {
            (State::Show(t), How::Show(on)) => t.set(on, now),
            (State::Zoom(e), How::Zoom(_, k)) => e.set(k, now),
            _ => {}
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        match self.how {
            How::Zoom(s, _) => Size::new(Length::Fixed(s.width), Length::Fixed(s.height)),
            _ => self.content.as_widget().size(),
        }
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let child = &mut tree.children[0];
        if let How::Zoom(size, _) = self.how {
            let content = self.content.as_widget_mut().layout(child, r, &layout::Limits::new(Size::ZERO, Size::INFINITE));
            let s = content.size();
            let at = Point::new((size.width - s.width) / 2.0, (size.height - s.height) / 2.0);
            return layout::Node::with_children(size, vec![content.move_to(at)]);
        }
        let content = self.content.as_widget_mut().layout(child, r, limits);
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
        let now = Instant::now();
        let redraw = matches!(event, Event::Window(window::Event::RedrawRequested(_)));
        let (open, busy) = match (tree.state.downcast_ref::<State>(), self.how) {
            (_, How::Rise(at)) => {
                let (t, busy) = How::risen(at, now);
                (t > 0.0, busy)
            }
            (State::Show(t), How::Show(on)) => (on, t.busy(now)),
            (State::Zoom(e), _) => (false, e.busy(now)),
            _ => (true, false),
        };
        if redraw && busy {
            shell.request_redraw();
        }
        if open || redraw {
            self.content.as_widget_mut().update(&mut tree.children[0], event, layout.child(0), if open { cursor } else { mouse::Cursor::Unavailable }, r, clipboard, shell, viewport);
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let now = Instant::now();
        let draw = |r: &mut iced::Renderer, style: &renderer::Style| self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.child(0), cursor, viewport);
        match (tree.state.downcast_ref::<State>(), self.how) {
            (_, How::Rise(at)) => match How::risen(at, now).0 {
                0.0 => {}
                1.0 => draw(r, style),
                t => motion::faded(t, style, |style| r.with_translation(Vector::new(0.0, RISE * (1.0 - t)), |r| draw(r, style))),
            },
            (State::Show(t), _) => match t.get(now) {
                0.0 => {}
                t => motion::faded(t, style, |style| draw(r, style)),
            },
            (State::Zoom(e), _) => {
                let (b, k) = (layout.bounds(), e.get(now));
                let c = b.center();
                let place = Transformation::translate(c.x * (1.0 - k), c.y * (1.0 - k)) * Transformation::scale(k);
                r.with_layer(b, |r| r.with_transformation(place, |r| draw(r, style)));
            }
            _ => draw(r, style),
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        let open = match self.how {
            How::Rise(at) => How::risen(at, Instant::now()).0 > 0.0,
            How::Show(on) => on,
            How::Zoom(..) => false,
        };
        if !open {
            return mouse::Interaction::default();
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.child(0), cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Wrap<'a, M>> for Element<'a, M> {
    fn from(w: Wrap<'a, M>) -> Self {
        Element::new(w)
    }
}
