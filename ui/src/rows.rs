//! 드나들고 순서가 바뀌는 세로 목록.
//!
//! - 새 줄은 자리를 벌리며 나타나고, 떠나는 줄은 자리를 좁히며 사라진다
//! - 순서가 바뀌면 옛 자리에서 새 자리로 미끄러진다
//! - 처음 만들어질 때 있던 줄은 움직이지 않는다
//!
//! 떠나는 줄도 다 사라질 때까지는 넘겨줘야 한다 (`shown: false`). `Kept` 가 그 일을 해 준다.

use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Point, Rectangle, Size, Theme};

use crate::motion::{self, Glide, Tween};

/// 목록의 한 줄
pub struct Row<'a, M> {
    /// 같은 줄인지 알아보는 이름
    pub key: String,
    pub shown: bool,
    pub content: Element<'a, M>,
}

pub struct Rows<'a, M> {
    keys: Vec<(String, bool)>,
    contents: Vec<Element<'a, M>>,
}

pub fn rows<'a, M>(rows: impl IntoIterator<Item = Row<'a, M>>) -> Rows<'a, M> {
    let (keys, contents) = rows.into_iter().map(|r| ((r.key, r.shown), r.content)).unzip();
    Rows { keys, contents }
}

/// 줄 하나의 움직임
struct Slot {
    key: String,
    open: Tween,
    glide: Glide,
    /// 마지막으로 자리를 잡은 y (목록 안에서). 아직이면 None
    y: Option<f32>,
}

impl Slot {
    fn new((key, shown): &(String, bool), open: bool, now: Instant) -> Self {
        let mut slot = Self { key: key.clone(), open: Tween::new(open, motion::TOGGLE), glide: Glide::default(), y: None };
        slot.open.set(*shown, now);
        slot
    }

    fn busy(&self, now: Instant) -> bool {
        self.open.busy(now) || self.glide.busy(now)
    }
}

struct State {
    slots: Vec<Slot>,
    /// 순서가 바뀌고 아직 자리를 다시 잡지 않음
    moved: bool,
    /// 마지막으로 자리를 잡았을 때 움직이는 중이었나
    loose: bool,
}

/// 둘 다에 있는 줄들의 순서가 달라졌나
fn reordered(old: &[Slot], new: &[(String, bool)]) -> bool {
    let kept: Vec<_> = old.iter().map(|s| &s.key).filter(|k| new.iter().any(|(n, _)| n == *k)).collect();
    new.iter().map(|(k, _)| k).filter(|k| kept.contains(k)).ne(kept.iter().copied())
}

impl<M> Widget<M, Theme, iced::Renderer> for Rows<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let now = Instant::now();
        tree::State::new(State { slots: self.keys.iter().map(|k| Slot::new(k, k.1, now)).collect(), moved: false, loose: false })
    }

    fn children(&self) -> Vec<Tree> {
        self.contents.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State>();
        state.moved |= reordered(&state.slots, &self.keys);
        let mut old: Vec<_> = state.slots.drain(..).zip(tree.children.drain(..)).collect();
        for (key, content) in self.keys.iter().zip(&self.contents) {
            let (slot, child) = match old.iter().position(|(s, _)| s.key == key.0) {
                Some(i) => {
                    let (mut slot, mut child) = old.swap_remove(i);
                    slot.open.set(key.1, now);
                    child.diff(content);
                    (slot, child)
                }
                None => (Slot::new(key, false, now), Tree::new(content)),
            };
            state.slots.push(slot);
            tree.children.push(child);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State>();
        let limits = layout::Limits::new(Size::ZERO, Size::new(limits.max().width, f32::INFINITY));
        let moved = std::mem::take(&mut state.moved);
        state.loose = state.slots.iter().any(|s| s.busy(now));
        let mut y = 0.0;
        let mut nodes = vec![];
        for ((slot, content), child) in state.slots.iter_mut().zip(&mut self.contents).zip(&mut tree.children) {
            let node = content.as_widget_mut().layout(child, r, &limits);
            if let Some(old) = slot.y.filter(|_| moved) {
                slot.glide.from(old, y, motion::TOGGLE, now);
                state.loose |= slot.glide.busy(now);
            }
            let at = y + slot.glide.get(now);
            slot.y = Some(at);
            let height = node.size().height * slot.open.get(now);
            y += height;
            // 줄마다 자를 틀 + 내용
            nodes.push(layout::Node::with_children(Size::new(limits.max().width, height), vec![node]).move_to(Point::new(0.0, at)));
        }
        layout::Node::with_children(Size::new(limits.max().width, y), nodes)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &iced::Renderer, operation: &mut dyn Operation) {
        for (((content, child), l), (_, shown)) in self.contents.iter_mut().zip(&mut tree.children).zip(layout.children()).zip(&self.keys) {
            if *shown {
                content.as_widget_mut().operate(child, l.children().next().unwrap(), r, operation);
            }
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
            // 마지막 한 번은 움직임이 끝난 자리로
            let state = tree.state.downcast_ref::<State>();
            let now = Instant::now();
            if state.loose || state.slots.iter().any(|s| s.busy(now)) {
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }
        for (((content, child), l), (_, shown)) in self.contents.iter_mut().zip(&mut tree.children).zip(layout.children()).zip(&self.keys) {
            if *shown {
                content.as_widget_mut().update(child, event, l.children().next().unwrap(), cursor, r, clipboard, shell, viewport);
            }
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let now = Instant::now();
        let state = tree.state.downcast_ref::<State>();
        for (((content, child), l), slot) in self.contents.iter().zip(&tree.children).zip(layout.children()).zip(&state.slots) {
            let Some(clip) = l.bounds().intersection(viewport) else { continue };
            let inner = l.children().next().unwrap();
            match slot.open.get(now) {
                0.0 => {}
                k if k < 1.0 => r.with_layer(clip, |r| motion::faded(k, style, |style| content.as_widget().draw(child, r, theme, style, inner, cursor, &clip))),
                _ => content.as_widget().draw(child, r, theme, style, inner, cursor, viewport),
            }
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        let all = self.contents.iter().zip(&tree.children).zip(layout.children()).zip(&self.keys);
        all.filter(|(_, (_, shown))| *shown)
            .map(|(((content, child), l), _)| content.as_widget().mouse_interaction(child, l.children().next().unwrap(), cursor, viewport, r))
            .max()
            .unwrap_or_default()
    }
}

impl<'a, M: 'a> From<Rows<'a, M>> for Element<'a, M> {
    fn from(s: Rows<'a, M>) -> Self {
        Element::new(s)
    }
}

/// 화면에 보이는 줄들: 목록에서 빠진 것을 다 사라질 때까지 들고 있는다
#[derive(Debug)]
pub struct Kept<T>(Vec<(T, Option<Instant>)>);

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self(vec![])
    }
}

impl<T: Clone> Kept<T> {
    /// 움직임 없이 통째로 바꾼다 (목록이 안 보일 때)
    pub fn reset(&mut self, new: &[T]) {
        self.0 = new.iter().map(|t| (t.clone(), None)).collect();
    }

    /// 새 목록에 맞춘다. 빠진 줄은 앞에 있던 줄 바로 뒤에 잠시 남는다
    pub fn sync(&mut self, new: &[T], same: impl Fn(&T, &T) -> bool) {
        let old = std::mem::take(&mut self.0);
        self.reset(new);
        let mut after = 0;
        for (item, gone) in old {
            if let Some(i) = self.0.iter().position(|(t, _)| same(t, &item)) {
                after = i + 1;
                continue;
            }
            let gone = gone.unwrap_or_else(Instant::now);
            if motion::enabled() && gone.elapsed() < motion::TOGGLE.duration {
                self.0.insert(after, (item, Some(gone)));
                after += 1;
            }
        }
    }

    /// (줄, 아직 있나)
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&T, bool)> {
        self.0.iter().map(|(t, gone)| (t, gone.is_none()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(k: &Kept<&'static str>) -> Vec<(&'static str, bool)> {
        k.iter().map(|(t, on)| (*t, on)).collect()
    }

    #[test]
    fn gone_rows_stay_in_place() {
        let mut k = Kept::default();
        k.reset(&["a", "b", "c", "d"]);
        k.sync(&["a", "c", "e", "d"], |x, y| x == y);
        assert_eq!(now(&k), [("a", true), ("b", false), ("c", true), ("e", true), ("d", true)]);
        // 사라지는 중에 돌아오면 다시 보인다
        k.sync(&["a", "b", "c"], |x, y| x == y);
        assert_eq!(now(&k), [("a", true), ("b", true), ("c", true), ("e", false), ("d", false)]);
        k.reset(&["c"]);
        assert_eq!(now(&k), [("c", true)]);
    }

    #[test]
    fn only_a_changed_order_glides() {
        let slots = |s: &[&str]| s.iter().map(|k| Slot::new(&(k.to_string(), true), true, Instant::now())).collect::<Vec<_>>();
        let keys = |s: &[&str]| s.iter().map(|k| (k.to_string(), true)).collect::<Vec<_>>();
        assert!(!reordered(&slots(&["a", "b", "c"]), &keys(&["a", "x", "c", "y"])));
        assert!(reordered(&slots(&["a", "b", "c"]), &keys(&["c", "a", "b"])));
    }
}
