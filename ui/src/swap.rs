//! 갈아 끼우기: 열쇠(`key`)가 바뀌면 옛 내용은 사라지고 새 내용이 떠오른다. 폭이 다르면 폭도 부드럽게 바뀐다.
//! 도중에 원래 것으로 돌아오면 사라지던 것이 그대로 되살아난다.
//!
//! ```ignore
//! swap("연결됨", |s| text(*s).into()).end()
//! ```

use std::cell::RefCell;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Element, Event, Length, Point, Rectangle, Size, Theme};

use crate::motion::{self, Glide, Tween};

type Make<'a, K, M> = Box<dyn Fn(&K) -> Element<'a, M> + 'a>;

pub struct Swap<'a, K, M> {
    key: K,
    make: Make<'a, K, M>,
    now: Element<'a, M>,
    /// 사라지는 중인 것들 (State 의 gone 과 같은 순서)
    gone: RefCell<Vec<Element<'a, M>>>,
    /// 폭이 바뀌는 동안 맞출 곳: 0 왼쪽, 0.5 가운데, 1 오른쪽
    align: f32,
}

/// `key` 로 만든 내용. 내용은 열쇠에만 달려 있어야 한다 (옛 열쇠로도 다시 만들므로)
pub fn swap<'a, K, M>(key: K, make: impl Fn(&K) -> Element<'a, M> + 'a) -> Swap<'a, K, M> {
    Swap { now: make(&key), key, make: Box::new(make), gone: RefCell::default(), align: 0.0 }
}

impl<K, M> Swap<'_, K, M> {
    /// 가운데에 놓이는 글자
    pub fn center(self) -> Self {
        Self { align: 0.5, ..self }
    }

    /// 오른쪽 끝에 놓이는 글자
    pub fn end(self) -> Self {
        Self { align: 1.0, ..self }
    }
}

struct State<K> {
    key: K,
    shown: Tween,
    gone: Vec<(K, Tween)>,
    width: Glide,
    /// 마지막으로 그린 폭
    laid: f32,
    /// 열쇠가 바뀌고 아직 폭을 재지 않음
    turned: bool,
}

/// 한꺼번에 사라지는 중인 것은 이만큼만
const KEEP: usize = 3;

impl<K: Clone + PartialEq + 'static, M> Widget<M, Theme, iced::Renderer> for Swap<'_, K, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<K>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { key: self.key.clone(), shown: Tween::new(true, motion::TOGGLE), gone: vec![], width: Glide::default(), laid: 0.0, turned: false })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.now)]
    }

    fn diff(&self, tree: &mut Tree) {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State<K>>();
        if state.key != self.key {
            // tree.children = [지금 것, 사라지는 것들…]
            let mut old = state.shown;
            old.set(false, now);
            let back = state.gone.iter().position(|(k, _)| *k == self.key);
            state.gone.insert(0, (std::mem::replace(&mut state.key, self.key.clone()), old));
            let (child, mut shown) = match back {
                Some(i) => (tree.children.remove(i + 1), state.gone.remove(i + 1).1),
                None => (Tree::new(&self.now), Tween::new(false, motion::TOGGLE)),
            };
            shown.set(true, now);
            (state.shown, state.turned) = (shown, true);
            tree.children.insert(0, child);
        }
        let keep = state.gone.iter().take(KEEP).take_while(|(_, t)| t.busy(now)).count();
        state.gone.truncate(keep);
        tree.children.truncate(keep + 1);
        let gone: Vec<_> = state.gone.iter().map(|(k, _)| (self.make)(k)).collect();
        tree.children[0].diff(&self.now);
        for (t, e) in tree.children[1..].iter_mut().zip(&gone) {
            t.diff(e);
        }
        *self.gone.borrow_mut() = gone;
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State<K>>();
        let limits = limits.loose();
        let all = std::iter::once(&mut self.now).chain(self.gone.get_mut());
        let nodes: Vec<_> = all.zip(&mut tree.children).map(|(e, t)| e.as_widget_mut().layout(t, r, &limits)).collect();
        let want = nodes[0].size();
        if std::mem::take(&mut state.turned) {
            state.width.from(state.laid, want.width, motion::TOGGLE, now);
        }
        state.laid = (want.width + state.width.get(now)).clamp(0.0, limits.max().width);
        let size = Size::new(state.laid, want.height);
        let place = |n: layout::Node| {
            let s = n.size();
            n.move_to(Point::new((size.width - s.width) * self.align, (size.height - s.height) / 2.0))
        };
        layout::Node::with_children(size, nodes.into_iter().map(place).collect())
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
            let state = tree.state.downcast_mut::<State<K>>();
            if state.width.busy(now) || (layout.children().next().unwrap().bounds().width - state.laid).abs() > 0.01 {
                shell.invalidate_layout();
                shell.request_redraw();
            }
            if state.shown.busy(now) || state.gone.iter().any(|(_, t)| t.busy(now)) {
                shell.request_redraw();
            }
        }
        // 안의 것도 스스로 움직일 수 있다 (`gauge`)
        let all = std::iter::once(&mut self.now).chain(self.gone.get_mut());
        for ((e, t), l) in all.zip(&mut tree.children).zip(layout.children()) {
            e.as_widget_mut().update(t, event, l, cursor, r, clipboard, shell, viewport);
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let now = Instant::now();
        let state = tree.state.downcast_ref::<State<K>>();
        let gone = self.gone.borrow();
        let all = std::iter::once((&self.now, &state.shown)).chain(gone.iter().zip(state.gone.iter().map(|(_, t)| t)));
        for (((e, tween), t), l) in all.zip(&tree.children).zip(layout.children()) {
            let k = motion::through(tween.get(now));
            if k > 0.0 {
                motion::faded(k, style, |style| e.as_widget().draw(t, r, theme, style, l, cursor, viewport));
            }
        }
    }
}

impl<'a, K: Clone + PartialEq + 'static, M: 'a> From<Swap<'a, K, M>> for Element<'a, M> {
    fn from(s: Swap<'a, K, M>) -> Self {
        Element::new(s)
    }
}
