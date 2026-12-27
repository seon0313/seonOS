//! 로그인 요소 하나(시각, 로고, 이름, 비밀번호 칸)의 나타나기와 사라지기.
//!
//! 시트의 순서 그대로: 사라질 때는 칸 → 이름 → 로고 → 시각, 나타날 때는 거꾸로. 도중에 뒤집어도 그 자리에서 이어진다.

use std::cell::Cell;
use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Rectangle, Size, Theme, Transformation, Vector};
use seon_anim::{lerp, preset::ms, Animation, Curve, Preset};
use seon_ui::motion;

/// 숨었을 때의 모습과, 나타나고 사라지는 때
#[derive(Clone, Copy)]
pub struct Moves {
    rise: f32,
    scale: f32,
    enter: Duration,
    exit: (Preset, Duration),
}

const ENTER: Preset = Preset { duration: ms(300), curve: Curve::Enter };
const fn exit(n: u64) -> Preset {
    Preset { duration: ms(n), curve: Curve::Exit }
}

pub const TIME: Moves = Moves { rise: -20.0, scale: 1.0, enter: ms(0), exit: (exit(200), ms(40)) };
pub const LOGO: Moves = Moves { rise: 0.0, scale: 0.94, enter: ms(40), exit: (exit(180), ms(40)) };
pub const NAME: Moves = Moves { rise: -6.0, scale: 1.0, enter: ms(80), exit: (exit(160), ms(20)) };
pub const FIELD: Moves = Moves { rise: -6.0, scale: 1.0, enter: ms(100), exit: (exit(160), ms(0)) };

/// 모두 사라지는 데 걸리는 시간
pub fn gone() -> Duration {
    if motion::enabled() { ms(240) } else { Duration::ZERO }
}

/// 비밀번호가 틀렸을 때 칸이 좌우로 흔들린다: (때, 자리)
const SHAKE: [(f64, f64); 5] = [(0.0, 0.0), (0.2, -6.0), (0.45, 5.0), (0.7, -3.0), (1.0, 0.0)];
const SHAKE_TIME: Duration = ms(300);

fn shaken(since: Duration) -> f32 {
    let t = since.as_secs_f64() / SHAKE_TIME.as_secs_f64();
    let step = SHAKE.windows(2).find(|w| t < w[1].0);
    step.map_or(0.0, |w| lerp(w[0].1, w[1].1, Curve::Standard.apply((t - w[0].0) / (w[1].0 - w[0].0)))) as f32
}

thread_local! {
    /// 지금 그리는 요소가 밀린 만큼 (비밀번호 칸 뒤 블러의 자리)
    static MOVED: Cell<Vector> = const { Cell::new(Vector::ZERO) };
}

pub fn moved() -> Vector {
    MOVED.get()
}

pub struct Part<'a, M> {
    content: Element<'a, M>,
    moves: Moves,
    shown: bool,
    /// 흔들기 시작한 때
    shake: Option<Instant>,
}

pub fn part<'a, M>(content: impl Into<Element<'a, M>>, moves: Moves, shown: bool) -> Part<'a, M> {
    Part { content: content.into(), moves, shown, shake: None }
}

impl<M> Part<'_, M> {
    pub fn shake(mut self, since: Option<Instant>) -> Self {
        self.shake = since;
        self
    }
}

impl<M> Widget<M, Theme, iced::Renderer> for Part<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Animation>()
    }

    fn state(&self) -> tree::State {
        let at = if self.shown { 1.0 } else { 0.0 };
        tree::State::new(Animation::new(at, at, ENTER))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        let (anim, now) = (tree.state.downcast_mut::<Animation>(), Instant::now());
        let to = if self.shown { 1.0 } else { 0.0 };
        if anim.to != to {
            let (preset, wait) = if self.shown { (ENTER, self.moves.enter) } else { self.moves.exit };
            *anim = Animation::starting_at(anim.value(now), to, preset, now + wait);
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], r, limits);
        layout::Node::with_children(content.size(), vec![content])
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
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let busy = !tree.state.downcast_ref::<Animation>().is_done(Instant::now()) || self.shake.is_some_and(|t| t.elapsed() < SHAKE_TIME);
            if motion::enabled() && busy {
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout.children().next().unwrap(), cursor, r, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let anim = tree.state.downcast_ref::<Animation>();
        let t = if motion::enabled() { anim.value(Instant::now()) as f32 } else { anim.to as f32 };
        let shake = self.shake.filter(|_| motion::enabled()).map_or(0.0, |since| shaken(since.elapsed()));
        let by = Vector::new(shake, self.moves.rise * (1.0 - t));
        let k = 1.0 - (1.0 - self.moves.scale) * (1.0 - t);
        let c = layout.bounds().center();
        // 가운데를 두고 작아지며 밀린다
        let place = Transformation::translate(by.x + c.x * (1.0 - k), by.y + c.y * (1.0 - k)) * Transformation::scale(k);
        MOVED.set(by);
        // 다 사라진 뒤에도 그린다: 칸 뒤 블러의 투명도가 0 인 것을 알려야 한다
        r.with_transformation(place, |r| {
            motion::faded(t, style, |style| {
                self.content.as_widget().draw(&tree.children[0], r, theme, style, layout.children().next().unwrap(), cursor, viewport);
            });
        });
        MOVED.set(Vector::ZERO);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        if !self.shown {
            return mouse::Interaction::default();
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().unwrap(), cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Part<'a, M>> for Element<'a, M> {
    fn from(p: Part<'a, M>) -> Self {
        Element::new(p)
    }
}

#[test]
fn shakes_and_settles() {
    assert_eq!(shaken(ms(0)), 0.0);
    assert!((shaken(ms(60)) + 6.0).abs() < 0.01);
    assert!(shaken(ms(135)) > 4.9);
    assert_eq!(shaken(ms(300)), 0.0);
}
