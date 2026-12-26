//! 여러 화면 중 하나: 바꾸면 옛 화면은 옆으로 물러나며 사라지고, 새 화면이 반대쪽에서 들어온다. 높이도 함께 바뀐다.
//! 앞 화면(0번)은 왼쪽, 나머지는 오른쪽에 있는 셈이라 들어갈 때와 돌아올 때 방향이 반대다.
//! 도중에 되돌리면 그 자리에서 돌아온다. 안 보이는 화면은 상태를 남기지 않는다 (다음에 열면 처음 모습).

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Rectangle, Size, Theme, Vector};

use crate::motion::{self, Glide, Tween};

pub struct Pages<'a, M> {
    pages: Vec<Element<'a, M>>,
    current: usize,
    slide: f32,
}

pub fn pages<'a, M>(pages: impl IntoIterator<Item = Element<'a, M>>, current: usize) -> Pages<'a, M> {
    Pages { pages: pages.into_iter().collect(), current, slide: 0.0 }
}

impl<M> Pages<'_, M> {
    /// 옆으로 움직이는 거리 (안 주면 제자리에서 바뀐다)
    pub fn slide(self, slide: f32) -> Self {
        Self { slide, ..self }
    }
}

struct State {
    current: usize,
    shown: Vec<Tween>,
    /// 그릴 화면 (사라지는 중인 것 포함). 나머지는 자리도 상태도 없다
    live: Vec<bool>,
    height: Glide,
    /// 마지막으로 그린 높이
    laid: f32,
    turned: bool,
    /// 마지막으로 자리를 잡았을 때 움직이는 중이었나
    loose: bool,
}

impl State {
    fn busy(&self, now: Instant) -> bool {
        self.height.busy(now) || self.shown.iter().any(|t| t.busy(now))
    }
}

impl<M> Widget<M, Theme, iced::Renderer> for Pages<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let on = |i| i == self.current;
        tree::State::new(State {
            current: self.current,
            shown: (0..self.pages.len()).map(|i| Tween::new(on(i), motion::TOGGLE)).collect(),
            live: (0..self.pages.len()).map(on).collect(),
            height: Glide::default(),
            laid: 0.0,
            turned: false,
            loose: false,
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.pages.iter().enumerate().map(|(i, p)| if i == self.current { Tree::new(p) } else { Tree::empty() }).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State>();
        if state.current != self.current {
            state.current = self.current;
            state.turned = true;
        }
        for (i, page) in self.pages.iter().enumerate() {
            state.shown[i].set(i == self.current, now);
            let was = std::mem::replace(&mut state.live[i], i == self.current || state.shown[i].busy(now));
            match (was, state.live[i]) {
                (true, true) => tree.children[i].diff(page),
                (false, true) => tree.children[i] = Tree::new(page),
                (_, false) => tree.children[i] = Tree::empty(),
            }
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State>();
        let limits = limits.loose();
        let nodes: Vec<_> = self
            .pages
            .iter_mut()
            .zip(&mut tree.children)
            .zip(&state.live)
            .map(|((p, t), live)| if *live { p.as_widget_mut().layout(t, r, &limits) } else { layout::Node::default() })
            .collect();
        let want = nodes[self.current].size().height;
        if std::mem::take(&mut state.turned) {
            state.height.from(state.laid, want, motion::TOGGLE, now);
        }
        state.laid = want + state.height.get(now);
        state.loose = state.height.busy(now);
        layout::Node::with_children(Size::new(limits.max().width, state.laid), nodes)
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
            let state = tree.state.downcast_ref::<State>();
            let now = Instant::now();
            if state.loose {
                shell.invalidate_layout();
            }
            if state.loose || state.busy(now) {
                shell.request_redraw();
            }
        }
        let i = self.current;
        self.pages[i].as_widget_mut().update(&mut tree.children[i], event, layout.child(i), cursor, r, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let now = Instant::now();
        let state = tree.state.downcast_ref::<State>();
        let draw = |i: usize, r: &mut iced::Renderer, style: &renderer::Style, viewport: &Rectangle| {
            self.pages[i].as_widget().draw(&tree.children[i], r, theme, style, layout.child(i), cursor, viewport);
        };
        if !state.loose && !state.busy(now) {
            return draw(self.current, r, style, viewport);
        }
        let Some(clip) = layout.bounds().intersection(viewport) else { return };
        r.with_layer(clip, |r| {
            // 사라지는 것 먼저, 지금 것을 위에
            let gone = (0..self.pages.len()).filter(|&i| i != self.current && state.live[i]);
            for i in gone.chain([self.current]) {
                let t = state.shown[i].get(now);
                let x = (1.0 - t) * self.slide * if i == 0 { -1.0 } else { 1.0 };
                let shift = Vector::new(x, 0.0);
                r.with_translation(shift, |r| motion::faded(motion::through(t), style, |style| draw(i, r, style, &(clip - shift))));
            }
        });
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        let i = self.current;
        self.pages[i].as_widget().mouse_interaction(&tree.children[i], layout.child(i), cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Pages<'a, M>> for Element<'a, M> {
    fn from(s: Pages<'a, M>) -> Self {
        Element::new(s)
    }
}
