//! 설정 앱 공용 위젯. 모양은 전부 seon-theme 값 (design/components.css 와 같은 규칙).

use iced::widget::{button, column, container, row, rule, svg, text, toggler, Space};
use iced::{border, font, Alignment, Background, Border, Color, Element, Font, Length, Theme};
use seon_theme::{color, radius};

use crate::Message;

pub const BOLD: Font = seon_theme::font::weight(font::Weight::Semibold);

fn c(rgba: seon_theme::Rgba) -> Color {
    rgba.into()
}

pub fn theme() -> Theme {
    Theme::custom(
        "seonOS",
        iced::theme::Palette {
            background: c(color::SURFACE_1),
            text: c(color::ON_SURFACE),
            primary: c(color::PRIMARY),
            success: c(color::MAXIMIZE),
            warning: c(color::MINIMIZE),
            danger: c(color::CLOSE),
        },
    )
}

pub fn sidebar() -> container::Style {
    container::Style {
        background: Some(c(color::SURFACE).into()),
        border: Border { color: c(color::HAIRLINE), width: 1.0, radius: 0.0.into() },
        ..Default::default()
    }
}

/// 왼쪽 목록 항목: 알약. 선택되면 강조 배경
pub fn nav_item<'a>(icon: &'static str, label: &'a str, selected: bool, msg: Message) -> Element<'a, Message> {
    let fg = c(if selected { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE_VARIANT });
    let glyph = svg(svg::Handle::from_memory(icon.as_bytes())).width(18).height(18).style(move |_, _| svg::Style { color: Some(fg) });
    let label = text(label).color(fg).font(if selected { BOLD } else { seon_theme::font::DEFAULT });
    button(row![glyph, label].spacing(12).align_y(Alignment::Center))
        .width(Length::Fill)
        .padding([9, 14])
        .style(move |_, status| button::Style {
            background: if selected {
                Some(c(color::PRIMARY_CONTAINER).into())
            } else {
                hover_layer(status)
            },
            border: border::rounded(radius::FULL),
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

/// M3 상태 레이어: 호버/누름 때 살짝 밝게
fn hover_layer(status: button::Status) -> Option<Background> {
    match status {
        button::Status::Hovered => Some(c(color::HOVER).into()),
        button::Status::Pressed => Some(c(color::PRESSED).into()),
        _ => None,
    }
}

/// 둥근 카드. 행 사이에 얇은 구분선
pub fn card(rows: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    let mut items = column![];
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            items = items.push(rule::horizontal(1).style(|_| rule::Style {
                color: c(color::HAIRLINE),
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }));
        }
        items = items.push(r);
    }
    container(items)
        .padding([4, 16])
        .width(Length::Fill)
        .style(|_| container::Style { background: Some(c(color::SURFACE_2).into()), border: border::rounded(radius::LG), ..Default::default() })
        .into()
}

/// 왼쪽 이름 + 설명, 오른쪽 컨트롤
pub fn setting_row<'a>(label: &'a str, hint: &'a str, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let mut left = column![text(label).font(seon_theme::font::weight(font::Weight::Medium))].spacing(2);
    if !hint.is_empty() {
        left = left.push(text(hint).size(12).color(c(color::ON_SURFACE_VARIANT)));
    }
    container(row![left, Space::new().width(Length::Fill), control.into()].align_y(Alignment::Center))
        .padding([10, 0])
        .height(Length::Shrink)
        .into()
}

/// M3 스위치: 꺼지면 테두리 + 작은 손잡이, 켜지면 강조 색 + 큰 손잡이
pub fn switch<'a>(on: bool, f: impl Fn(bool) -> Message + 'a) -> Element<'a, Message> {
    toggler(on)
        .size(22)
        .on_toggle(f)
        .style(|_, status| {
            let on = matches!(status, toggler::Status::Active { is_toggled: true } | toggler::Status::Hovered { is_toggled: true });
            toggler::Style {
                background: c(if on { color::PRIMARY } else { color::SURFACE_4 }).into(),
                background_border_width: if on { 0.0 } else { 1.5 },
                background_border_color: c(color::OUTLINE),
                foreground: c(if on { color::ON_PRIMARY } else { color::OUTLINE }).into(),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: None,
                border_radius: None,
                padding_ratio: if on { 0.12 } else { 0.27 },
            }
        })
        .into()
}

/// 세그먼트: 여러 선택지 중 하나 (알약 안의 알약)
pub fn segmented<'a>(options: impl IntoIterator<Item = (String, bool, Message)>) -> Element<'a, Message> {
    let buttons = options.into_iter().map(|(label, on, msg)| {
        let fg = c(if on { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE_VARIANT });
        button(text(label).color(fg).font(if on { BOLD } else { seon_theme::font::DEFAULT }))
            .padding([5, 14])
            .style(move |_, status| button::Style {
                background: if on { Some(c(color::PRIMARY_CONTAINER).into()) } else { hover_layer(status) },
                border: border::rounded(radius::FULL),
                ..Default::default()
            })
            .on_press(msg)
            .into()
    });
    container(row(buttons).spacing(2))
        .padding(3)
        .style(|_| container::Style { background: Some(c(color::SURFACE_3).into()), border: border::rounded(radius::FULL), ..Default::default() })
        .into()
}
