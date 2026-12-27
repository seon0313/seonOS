//! 로그인 화면의 배치 (시트 "로그인"). 상자 없이 배경 위에 바로.

use chrono::{Datelike, Local, Timelike};
use iced::widget::{column, container, mouse_area, responsive, row, stack, text, text_input, Space};
use iced::{font::Weight, mouse, Alignment, Border, Color, Element, Length, Padding};
use seon_login::{Refused, Secret};
use seon_theme::{font, login as size, Rgba};
use seon_ui::{color, glyph, motion, spinner};

use crate::glass::Glass;
use crate::part::{part, FIELD, LOGO, NAME, TIME};
use crate::{field, Login, Message, Phase};

const LOGO_SVG: &str = include_str!("../../settings/assets/logo.svg");

pub fn view(login: &Login) -> Element<'_, Message> {
    responsive(move |screen| {
        let top = |content, ratio: f32| {
            container(content).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).padding(Padding { top: (screen.height * ratio).round(), ..Padding::ZERO })
        };
        stack![top(clock(login), size::TIME_TOP), top(person(login), size::NAME_TOP)].into()
    })
    .into()
}

/// 이 색의 글자. 나타나고 사라지는 동안 함께 옅어진다
fn ink<'a>(content: impl text::IntoFragment<'a>, size: f32, weight: Weight, c: Rgba) -> text::Text<'a> {
    text(content).size(size).line_height(1.35).font(font::weight(weight)).style(move |_| text::Style { color: Some(shade(c)) })
}

fn shade(c: Rgba) -> Color {
    color(c.faded(motion::opacity()))
}

/// 아이콘의 색을 정한다 (아이콘은 둘러싼 글자색을 따라간다)
fn tinted<'a>(content: impl Into<Element<'a, Message>>, c: Rgba) -> container::Container<'a, Message> {
    container(content).style(move |_| container::Style { text_color: Some(shade(c)), ..Default::default() })
}

fn clock(login: &Login) -> Element<'_, Message> {
    let c = size::ink(login.config.mode);
    let now = Local::now();
    let day = ["월", "화", "수", "목", "금", "토", "일"][now.weekday().num_days_from_monday() as usize];
    let date = format!("{}월 {}일 {day}요일", now.month(), now.day());
    // 상단바의 시계처럼 12시간제
    let time = format!("{}:{:02}", now.hour12().1, now.minute());
    let (svg, w, h) = seon_icons::digits::clock(&time, size::TIME);
    let time = tinted(glyph(svg, w, h), c.time);
    part(column![ink(date, size::DATE, Weight::Medium, c.soft), time].align_x(Alignment::Center), TIME, login.shown).into()
}

fn person(login: &Login) -> Element<'_, Message> {
    let shown = login.shown;
    let c = size::ink(login.config.mode);
    let logo = part(tinted(glyph(LOGO_SVG.into(), size::LOGO, size::LOGO), c.text), LOGO, shown);
    let name = login.people.get(login.who).map_or("", |p| p.name.as_str());
    let name = ink(name, size::NAME, Weight::Semibold, c.text);
    // 여러 사람이 쓰는 컴퓨터에서만: 이름을 누르면 다음 사람
    let name: Element<_> = if login.people.len() > 1 {
        let next = tinted(glyph(seon_icons::down(), 14.0, 14.0), c.soft);
        // 화살표가 붙어도 이름은 가운데
        let line = row![Space::new().width(20), name, next].spacing(0).align_y(Alignment::Center);
        mouse_area(line.push(Space::new().width(6))).on_press(Message::Person(1)).interaction(mouse::Interaction::Pointer).into()
    } else {
        name.into()
    };
    column![
        logo,
        Space::new().height(14),
        part(name, NAME, shown),
        Space::new().height(18),
        part(password(login), FIELD, shown).shake(login.refused),
        Space::new().height(12),
        part(ink(message(login.phase), font::BODY, Weight::Medium, c.soft), FIELD, shown),
    ]
    .align_x(Alignment::Center)
    .into()
}

fn password(login: &Login) -> Element<'_, Message> {
    let c = size::ink(login.config.mode);
    let busy = !login.shown || login.phase == Phase::Checking;
    // 보내고 나면 비밀번호는 지웠고, 글자 수만큼 자리만 채운다
    let filler = "x".repeat(login.sent);
    let value = if busy && login.password.is_empty() { &filler } else { login.password.reveal() };
    let mut input = text_input("비밀번호", value)
        .id(field())
        .secure(true)
        .size(14)
        .width(Length::Fill)
        .padding(Padding { left: 20.0, top: 12.0, bottom: 12.0, right: 0.0 })
        .style(move |_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: shade(c.text),
            placeholder: shade(c.text.faded(0.72)),
            value: shade(c.text),
            selection: shade(size::RING.faded(0.5)),
        });
    if !busy {
        input = input.on_input(|s| Message::Typed(Secret::new(s))).on_submit(Message::Enter);
    }
    let icon = if login.phase == Phase::Checking { spinner(seon_icons::ring, 18.0) } else { glyph(seon_icons::enter(), 18.0, 18.0) };
    let ready = busy || !login.password.is_empty();
    let enter = tinted(container(icon).center(size::FIELD_HEIGHT), c.text.faded(if ready { 1.0 } else { 0.5 }));
    let enter: Element<_> = if ready && !busy { mouse_area(enter).on_press(Message::Enter).interaction(mouse::Interaction::Pointer).into() } else { enter.into() };
    Glass { content: row![input, enter].into(), tint: c.field, ring: true }.into()
}

fn message(phase: Phase) -> &'static str {
    match phase {
        Phase::Idle => "",
        Phase::Checking => "확인 중...",
        Phase::Refused(why) => match why {
            Refused::Wrong => "비밀번호가 올바르지 않습니다.",
            Refused::TooMany => "로그인 시도 횟수를 초과했습니다. 잠시 후 다시 시도하십시오.",
            Refused::Expired => "비밀번호 또는 계정이 만료되었습니다.",
            Refused::Denied => "이 계정으로 로그인할 수 없습니다.",
            Refused::Broken => "비밀번호를 확인할 수 없습니다. 다시 시도하십시오.",
            Refused::Session => "세션을 시작할 수 없습니다. 다시 시도하십시오.",
        },
    }
}
