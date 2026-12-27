//! 단계 넘기기: 옛 화면은 옆으로 물러나며 사라지고(160ms), 새 화면이 반대쪽에서 들어온다(300ms). 앞으로 갈 때와 돌아올 때 방향이 반대다.
//! seon_ui::pages 와 달리 크기가 늘 같고, 나가는 것과 들어오는 것의 길이가 다르다. 안 보이는 화면은 상태를 남기지 않는다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Rectangle, Size, Theme, Vector};
use seon_anim::preset::{self, ms};
use seon_anim::{Animation, Curve, Preset};
use seon_ui::motion;

const SLIDE: f32 = 28.0;
const IN: Preset = Preset { duration: ms(300), curve: Curve::Enter };
const WAIT: std::time::Duration = ms(60);

pub struct Turn<'a, M> {
    pub pages: Vec<Element<'a, M>>,
    pub current: usize,
    /// 바꿀 때 움직이나 (독에서 다시 열며 바뀌는 것은 바로)
    pub slide: bool,
}

struct State {
    current: usize,
    /// 들어오는 것, 나가는 것과 그 번호, 앞으로 (1) / 뒤로 (-1)
    enter: Animation,
    gone: Option<(usize, Animation)>,
    way: f32,
}

impl State {
    fn busy(&self, now: Instant) -> bool {
        motion::enabled() && (!self.enter.is_done(now) || self.gone.is_some())
    }
}

fn still() -> Animation {
    Animation::new(1.0, 1.0, preset::MICRO)
}

impl<M> Widget<M, Theme, iced::Renderer> for Turn<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { current: self.current, enter: still(), gone: None, way: 1.0 })
    }

    fn children(&self) -> Vec<Tree> {
        self.pages.iter().enumerate().map(|(i, p)| if i == self.current { Tree::new(p) } else { Tree::empty() }).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State>();
        let was = (state.current, state.gone.map(|g| g.0));
        if state.current != self.current {
            state.way = if self.current > state.current { 1.0 } else { -1.0 };
            let old = std::mem::replace(&mut state.current, self.current);
            let moving = self.slide && motion::enabled();
            state.enter = if moving { Animation::starting_at(0.0, 1.0, IN, now + WAIT) } else { still() };
            state.gone = moving.then(|| (old, Animation::starting_at(0.0, 1.0, preset::CLOSE, now)));
        }
        state.gone = state.gone.filter(|(_, a)| motion::enabled() && !a.is_done(now));
        let gone = state.gone.map(|g| g.0);
        for (i, page) in self.pages.iter().enumerate() {
            match (i == was.0 || Some(i) == was.1, i == self.current || Some(i) == gone) {
                (true, true) => tree.children[i].diff(page),
                (false, true) => tree.children[i] = Tree::new(page),
                (_, false) => tree.children[i] = Tree::empty(),
            }
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let state = tree.state.downcast_ref::<State>();
        let gone = state.gone.map(|g| g.0);
        let nodes = self.pages.iter_mut().zip(&mut tree.children).enumerate();
        let nodes = nodes.map(|(i, (p, t))| if i == self.current || Some(i) == gone { p.as_widget_mut().layout(t, r, &limits.loose()) } else { layout::Node::default() });
        layout::Node::with_children(limits.max(), nodes.collect())
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &iced::Renderer, operation: &mut dyn Operation) {
        let i = self.current;
        self.pages[i].as_widget_mut().operate(&mut tree.children[i], layout.child(i), r, operation);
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
            state.gone = state.gone.filter(|(_, a)| !a.is_done(now));
            if state.busy(now) {
                shell.request_redraw();
            }
        }
        let i = self.current;
        self.pages[i].as_widget_mut().update(&mut tree.children[i], event, layout.child(i), cursor, r, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let now = Instant::now();
        let state = tree.state.downcast_ref::<State>();
        let mut draw = |i: usize, shift: f32, alpha: f32| {
            if alpha <= 0.0 {
                return;
            }
            motion::faded(alpha, style, |style| {
                r.with_translation(Vector::new(shift, 0.0), |r| self.pages[i].as_widget().draw(&tree.children[i], r, theme, style, layout.child(i), cursor, viewport));
            });
        };
        if let Some((i, a)) = state.gone.filter(|(i, _)| *i != self.current && layout.child(*i).bounds().width > 0.0) {
            let t = a.value(now) as f32;
            draw(i, -SLIDE * state.way * t, 1.0 - t);
        }
        let t = if motion::enabled() { state.enter.value(now) as f32 } else { 1.0 };
        draw(self.current, SLIDE * state.way * (1.0 - t), t);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        let i = self.current;
        self.pages[i].as_widget().mouse_interaction(&tree.children[i], layout.child(i), cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Turn<'a, M>> for Element<'a, M> {
    fn from(t: Turn<'a, M>) -> Self {
        Element::new(t)
    }
}
