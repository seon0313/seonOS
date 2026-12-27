//! Welcome 손글씨. 펜이 지나간 점마다 자리, 굵기, 때가 있고(assets/welcome.txt), 이웃한 두 점의 동그라미를 이으면 획이 된다.
//! 직접 그린 선이라 글꼴 라이선스가 없다.
//!
//! 매 프레임 지금 크기와 자리에 맞춰 픽셀로 만든다 → 창으로 옮겨 가며 작아지는 동안에도 또렷하다.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer};
use iced::{Color, Element, Length, Point, Rectangle, Size, Theme};
use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use seon_ui::motion;

use crate::intro::Intro;
use crate::look::tint;
use crate::stage::HEIGHT;

/// 그림의 격자
const GRID: Size = Size::new(1108.0, 277.0);
/// 처음 쓸 때의 크기, 창 안에서의 크기(비율)와 가운데 자리
const BIG: Size = Size::new(560.0, 140.0);
const SMALL: f32 = 0.47;
const SMALL_Y: f32 = 98.0;
/// 한 번에 다시 그리는 점의 수. 다 쓴 토막은 그림을 그대로 둔다
const PIECE: usize = 24;

struct Dot {
    x: f32,
    y: f32,
    width: f32,
    at: f32,
}

fn strokes() -> &'static [Vec<Dot>] {
    static STROKES: OnceLock<Vec<Vec<Dot>>> = OnceLock::new();
    STROKES.get_or_init(|| {
        let dot = |line: &str| {
            let v: Vec<f32> = line.split(' ').map(|v| v.parse().expect("welcome.txt")).collect();
            Dot { x: v[0], y: v[1], width: v[2], at: v[3] }
        };
        include_str!("../assets/welcome.txt").split("\n\n").map(|stroke| stroke.lines().map(dot).collect()).collect()
    })
}

/// 다 쓰는 데 걸리는 시간
pub fn duration() -> Duration {
    Duration::from_millis(strokes().last().unwrap().last().unwrap().at as u64)
}

/// 점들을 잇는 획
fn outline(dots: impl Iterator<Item = Dot>) -> Option<resvg::tiny_skia::Path> {
    let mut path = PathBuilder::new();
    let mut last: Option<Dot> = None;
    for b in dots {
        path.push_circle(b.x, b.y, b.width / 2.0);
        if let Some(a) = last {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l = dx.hypot(dy).max(1e-3);
            let (nx, ny) = (-dy / l, dx / l);
            let (ra, rb) = (a.width / 2.0, b.width / 2.0);
            // 동그라미와 같은 방향으로 돌아야 겹친 곳이 비지 않는다
            path.move_to(a.x - nx * ra, a.y - ny * ra);
            path.line_to(b.x - nx * rb, b.y - ny * rb);
            path.line_to(b.x + nx * rb, b.y + ny * rb);
            path.line_to(a.x + nx * ra, a.y + ny * ra);
            path.close();
        }
        last = Some(b);
    }
    path.finish()
}

impl Dot {
    fn copy(&self) -> Dot {
        Dot { ..*self }
    }

    fn toward(&self, b: &Dot, at: f32) -> Dot {
        let k = ((at - self.at) / (b.at - self.at).max(1.0)).clamp(0.0, 1.0);
        let l = |a: f32, b: f32| a + (b - a) * k;
        Dot { x: l(self.x, b.x), y: l(self.y, b.y), width: l(self.width, b.width), at }
    }
}

/// 획을 나눈 토막들
fn pieces() -> impl Iterator<Item = &'static [Dot]> {
    strokes().iter().flat_map(|s| (0..s.len() - 1).step_by(PIECE).map(move |i| &s[i..(i + PIECE + 1).min(s.len())]))
}

/// 어느 픽셀 크기로 그렸나: 폭, 높이, 배율, 왼쪽 위의 소수점, 색
#[derive(Clone, Copy, PartialEq)]
struct Frame {
    size: (u32, u32),
    scale: f32,
    at: (f32, f32),
    color: [u8; 4],
}

#[derive(Default)]
struct State {
    /// 다 쓴 토막까지 그려 둔 것
    base: Option<(Frame, usize, Pixmap)>,
    /// 지금 그림: 어디까지 썼을 때 그린 것인지
    now: Option<(Frame, f32, Handle)>,
}

impl State {
    fn picture(&mut self, frame: Frame, written: f32) -> Option<Handle> {
        let written = written.min(duration().as_millis() as f32);
        if let Some((f, w, handle)) = &self.now {
            if (*f, *w) == (frame, written) {
                return Some(handle.clone());
            }
        }
        if self.base.as_ref().is_none_or(|b| b.0 != frame) {
            self.base = Some((frame, 0, Pixmap::new(frame.size.0, frame.size.1)?));
        }
        let (_, done, base) = self.base.as_mut()?;
        let [r, g, b, a] = frame.color;
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.set_color_rgba8(r, g, b, a);
        let place = Transform::from_scale(frame.scale, frame.scale).post_translate(frame.at.0, frame.at.1);
        while let Some(piece) = pieces().nth(*done).filter(|p| p.last().unwrap().at <= written) {
            if let Some(path) = outline(piece.iter().map(Dot::copy)) {
                base.fill_path(&path, &paint, FillRule::Winding, place, None);
            }
            *done += 1;
        }
        let mut picture = base.clone();
        if let Some(piece) = pieces().nth(*done).filter(|p| p[0].at < written) {
            let n = piece.iter().position(|d| d.at > written).unwrap_or(piece.len() - 1);
            let tip = piece[n - 1].toward(&piece[n], written);
            if let Some(path) = outline(piece[..n].iter().map(Dot::copy).chain([tip])) {
                picture.fill_path(&path, &paint, FillRule::Winding, place, None);
            }
        }
        let handle = Handle::from_rgba(frame.size.0, frame.size.1, seon_apps::tile::straight(&picture));
        self.now = Some((frame, written, handle.clone()));
        Some(handle)
    }
}

/// 창 안의 자리에 놓인 Welcome. 펼쳐지기 전에는 화면 가운데에 크게 있다
pub fn welcome<'a, M: 'a>(intro: Intro, scale: f32) -> Element<'a, M> {
    Element::new(Welcome { intro, scale })
}

struct Welcome {
    intro: Intro,
    /// 화면 배율
    scale: f32,
}

impl<M> Widget<M, Theme, iced::Renderer> for Welcome {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RefCell<State>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(RefCell::new(State::default()))
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let now = Instant::now();
        let written = self.intro.written(now).as_millis().min(1 << 20) as f32;
        let opacity = motion::opacity();
        if written == 0.0 || opacity <= 0.0 {
            return;
        }
        let b = layout.bounds();
        let g = self.intro.grown(now);
        let k = 1.0 + (SMALL - 1.0) * g;
        let center = Point::new(b.center_x(), b.y + HEIGHT / 2.0 + (SMALL_Y - HEIGHT / 2.0) * g);
        let (w, h) = (BIG.width * k, BIG.height * k);
        // 화면 픽셀에 맞춘 상자 안에, 소수점은 그림 속에서
        let (x, y) = ((center.x - w / 2.0) * self.scale, (center.y - h / 2.0) * self.scale);
        let (x0, y0) = (x.floor(), y.floor());
        let size = ((x + w * self.scale).ceil() - x0, (y + h * self.scale).ceil() - y0);
        let ink: Color = tint().ink.alpha(1.0).into();
        let [cr, cg, cb, _] = ink.into_rgba8();
        let frame = Frame { size: (size.0 as u32, size.1 as u32), scale: BIG.width * k * self.scale / GRID.width, at: (x - x0, y - y0), color: [cr, cg, cb, 255] };
        let Some(handle) = tree.state.downcast_ref::<RefCell<State>>().borrow_mut().picture(frame, written) else { return };
        let bounds = Rectangle { x: (x0 + 0.01) / self.scale, y: (y0 + 0.01) / self.scale, width: size.0 / self.scale, height: size.1 / self.scale };
        r.draw_image(Image::new(handle).opacity(opacity).snap(true), bounds, Rectangle::INFINITE);
    }
}

#[test]
fn writes_in_order() {
    let all = || {
        let mut s = State::default();
        let frame = Frame { size: (560, 140), scale: 560.0 / GRID.width, at: (0.0, 0.0), color: [255; 4] };
        move |t: f32| {
            s.picture(frame, t);
            let (_, _, handle) = s.now.as_ref().unwrap();
            let Handle::Rgba { pixels, .. } = handle else { panic!() };
            pixels.chunks(4).map(|p| p[3] as u64).sum::<u64>()
        }
    };
    let mut ink = all();
    let steps: Vec<u64> = [1.0, 300.0, 600.0, 1200.0, 2350.0, 9000.0].map(&mut ink).into();
    assert!(steps.windows(2).all(|w| w[0] <= w[1]) && steps[0] > 0 && steps[3] < steps[4]);
    // 이어 그린 것과 한 번에 그린 것이 같다
    assert_eq!(all()(9000.0), steps[5]);
}
