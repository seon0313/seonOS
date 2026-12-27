//! 설치하는 동안, 설치 완료, 설치 실패. 진행률만큼 로고가 그려진다.

use std::cell::RefCell;
use std::time::Instant;

use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::widget::{column, container, row, Space};
use iced::{border, window, Alignment, Element, Event, Length, Rectangle, Size, Theme};
use resvg::{tiny_skia, usvg};
use seon_anim::{preset::ms, Animation, Curve, Preset};
use seon_theme::Rgba;
use seon_ui::{color, motion, swap};

use crate::app::Outcome;
use crate::engine::Phase;
use crate::look::{body, say, tint, Shade, W};
use crate::parts::{button, card, fact, line, plain, El};
use crate::wrap::rise;
use crate::{Message, Setup};

pub fn view(s: &Setup) -> El<'_> {
    let failed = matches!(s.outcome, Some((Outcome::Failed { .. }, _)));
    let part = match s.outcome {
        None => working(s),
        Some((Outcome::Done, at)) => rise(done(), Some(at), ms(0)).into(),
        Some((Outcome::Failed { erased }, at)) => rise(fail(s, erased), Some(at), ms(0)).into(),
    };
    container(column![logo(s.percent, failed, s.config.scale as f32), part].spacing(30).align_x(Alignment::Center)).center(Length::Fill).into()
}

fn working(s: &Setup) -> El<'_> {
    // 숫자마다 폭이 달라 흔들리지 않게 칸에 넣는다
    let digits = (s.percent as u32).to_string();
    let digits = digits.chars().map(|c| container(say(c.to_string(), 34.0, W::Bold).line_height(1.2)).center_x(21).into());
    let percent = row(digits).push(say("%", 34.0, W::Bold).line_height(1.2));
    let phase = match s.phase {
        Phase::Disk => "디스크 준비 중...",
        Phase::Files => "파일 복사 중...",
        Phase::Boot => "시동 설정 중...",
        Phase::Settings => "사용자 설정 적용 중...",
    };
    let phase = swap(phase, |p| say(*p, 15.0, W::Normal).hint().into()).center();
    column![
        percent,
        Space::new().height(6),
        phase,
        Space::new().height(32),
        button("데스크탑 보기", false, Some(Message::Tuck)),
        Space::new().height(18),
        body("설치하는 동안 전원을 끄거나 USB를 제거하지 마십시오.").quiet(),
    ]
    .align_x(Alignment::Center)
    .into()
}

fn done<'a>() -> El<'a> {
    let hint = |t| body(t).line_height(1.6).hint();
    column![
        say("설치 완료", 24.0, W::Bold).line_height(1.3),
        Space::new().height(8),
        hint("seonOS를 사용하려면 재시동하십시오."),
        hint("화면이 꺼지면 USB를 제거하십시오."),
        Space::new().height(30),
        row![button("나중에 재시동", false, Some(Message::Tuck)), button("재시동", true, Some(Message::End { restart: true }))].spacing(8),
    ]
    .align_x(Alignment::Center)
    .into()
}

fn fail(s: &Setup, erased: bool) -> El<'_> {
    let disk = s.chosen().map_or("디스크", |d| d.name.as_str());
    let state = match (erased, s.chosen().is_some_and(|d| d.parts.iter().any(|p| p.kind == crate::engine::Kind::Windows))) {
        (true, _) => "기존 데이터가 삭제되었으며 이 디스크로 시동할 수 없습니다.",
        (false, true) => "Windows와 파일은 변경되지 않았습니다.",
        (false, false) => "기존 파일은 변경되지 않았습니다.",
    };
    let facts = column![fact(disk, state, 44.0, None), line(), fact("현재 시스템", "USB에서 실행 중이며 계속 사용할 수 있습니다.", 44.0, None)];
    let log = s.show_log.then(|| {
        let lines = say(s.log.join("\n"), 12.0, W::Normal).font(iced::Font::MONOSPACE).line_height(1.6).hint();
        let log = container(lines).padding([12, 16]).width(520).style(|_| container::Style { background: Some(color(tint().well).into()), border: border::rounded(12), ..Default::default() });
        column![Space::new().height(10), log]
    });
    column![
        say("설치 실패", 24.0, W::Bold).line_height(1.3),
        Space::new().height(8),
        body(format!("{disk}에 파일을 쓰는 중 오류가 발생했습니다.")).hint(),
        Space::new().height(18),
        container(card(facts, [0, 18])).width(520),
    ]
    .push(log)
    .push(Space::new().height(20))
    .push(row![plain(if s.show_log { "로그 숨기기" } else { "로그 보기" }, Message::Log), button("다른 디스크 선택", false, Some(Message::Another)), button("다시 시도", true, Some(Message::Retry))].spacing(8))
    .align_x(Alignment::Center)
    .into()
}

// ── 로고

/// 로고의 선과 굵기, 길이. 펜이 지나가는 차례대로
const LINES: [(&str, f32, f32); 4] = [
    ("M420 130L212 130A86 86 0 0 0 126 216L126 362A86 86 0 0 0 212 448L358.08 448A84 84 0 0 0 430.39 406.75L569.61 171.25A84 84 0 0 1 641.92 130L788 130A86 86 0 0 1 874 216L874 362A86 86 0 0 1 788 448L580 448", 84.0, 1989.0),
    ("M406 592L500 680L594 592", 80.0, 258.0),
    ("M500 680V734", 80.0, 54.0),
    ("M126 598L126 780A86 86 0 0 0 212 866L788 866A86 86 0 0 0 874 780L874 598", 84.0, 1211.0),
];
const SIZE: Size = Size::new(132.0, 130.0);
/// 소식은 띄엄띄엄 온다 → 그 사이를 고르게 메운다
const FILL: Preset = Preset { duration: ms(120), curve: Curve::Linear };

fn logo<'a>(percent: f32, failed: bool, scale: f32) -> El<'a> {
    Element::new(Logo { percent, failed, scale })
}

struct Logo {
    percent: f32,
    failed: bool,
    scale: f32,
}

struct State {
    percent: Animation,
    faint: Animation,
    /// 마지막으로 그린 그림
    drawn: RefCell<Option<(String, Handle)>>,
}

fn picture(svg: &str, w: u32, h: u32) -> Option<Handle> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / tree.size().width(), h as f32 / tree.size().height()), &mut pixmap.as_mut());
    Some(Handle::from_rgba(w, h, seon_apps::tile::straight(&pixmap)))
}

/// 흐린 로고 위에 percent 만큼 그은 로고
fn drawing(percent: f32, track: Rgba, ink: Rgba, faint: f32) -> String {
    let path = |d: &str, w: f32, c: Rgba, more: String| format!(r#"<path d="{d}" stroke="rgb({},{},{})" stroke-opacity="{}" stroke-width="{w}"{more}/>"#, c.0, c.1, c.2, c.3);
    let mut out = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="84 88 832 820" fill="none" stroke-linecap="round" stroke-linejoin="round">"#);
    // 겹치는 곳이 진해지지 않게 바탕은 덩어리째 옅게
    out += &format!(r#"<g opacity="{}">"#, track.3);
    LINES.iter().for_each(|(d, w, _)| out += &path(d, *w, track.alpha(1.0), String::new()));
    out += &format!(r#"</g><g opacity="{faint}">"#);
    let mut left = percent / 100.0 * LINES.iter().map(|l| l.2).sum::<f32>();
    for (d, w, length) in LINES {
        if left > 0.0 {
            out += &path(d, w, ink.alpha(1.0), format!(r#" stroke-dasharray="{:.1} 9999""#, left.min(length)));
        }
        left -= length;
    }
    out + "</g></svg>"
}

impl<M> Widget<M, Theme, iced::Renderer> for Logo {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let still = |v: f64| Animation::new(v, v, FILL);
        tree::State::new(State { percent: still(self.percent as f64), faint: still(if self.failed { 0.4 } else { 1.0 }), drawn: RefCell::default() })
    }

    fn diff(&self, tree: &mut Tree) {
        let (state, now) = (tree.state.downcast_mut::<State>(), Instant::now());
        let to = self.percent as f64;
        if to < state.percent.to {
            // 다시 시작
            state.percent = Animation::new(to, to, FILL);
        } else if to != state.percent.to {
            state.percent.retarget(to, now);
        }
        let to = if self.failed { 0.4 } else { 1.0 };
        if to != state.faint.to {
            state.faint.retarget(to, now);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(SIZE.width), Length::Fixed(SIZE.height))
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(SIZE)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, _: Layout<'_>, _: mouse::Cursor, _: &iced::Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        let (state, now) = (tree.state.downcast_ref::<State>(), Instant::now());
        let moving = !state.percent.is_done(now) || !state.faint.is_done(now);
        if motion::enabled() && moving && matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let (state, now) = (tree.state.downcast_ref::<State>(), Instant::now());
        let at = |a: &Animation| if motion::enabled() { a.value(now) as f32 } else { a.to as f32 };
        let k = motion::opacity();
        if k <= 0.0 {
            return;
        }
        // 투명도는 그림을 낼 때 한 번만
        let track = seon_ui::palette(theme).separator;
        let svg = drawing(at(&state.percent), track.alpha(track.3 / k), tint().ink, at(&state.faint));
        let mut drawn = state.drawn.borrow_mut();
        if drawn.as_ref().is_none_or(|d| d.0 != svg) {
            let px = |v: f32| (v * self.scale).round() as u32;
            let Some(handle) = picture(&svg, px(SIZE.width), px(SIZE.height)) else { return };
            *drawn = Some((svg, handle));
        }
        let b = layout.bounds();
        // 화면 픽셀에 맞춘다
        let snap = |v: f32| ((v * self.scale).round() + 0.01) / self.scale;
        let b = Rectangle { x: snap(b.x), y: snap(b.y), ..b };
        r.draw_image(Image::new(drawn.as_ref().unwrap().1.clone()).opacity(k).snap(true), b, Rectangle::INFINITE);
    }
}

#[test]
fn draws_line_by_line() {
    let ink = |p| drawing(p, Rgba(0, 0, 0, 0.1), Rgba(1, 1, 1, 1.0), 1.0).matches("dasharray").count();
    assert_eq!([0.0, 10.0, 60.0, 100.0].map(ink), [0, 1, 2, 4]);
    assert!(picture(&drawing(46.0, Rgba(0, 0, 0, 0.1), Rgba(1, 1, 1, 1.0), 1.0), 132, 130).is_some());
}
