//! 설정 앱만 쓰는 부품: 왼쪽 목록(사이드바)과 그 항목. 나머지는 전부 seon-ui.

use iced::widget::{column, container, row, rule, svg, text};
use iced::{font, Alignment, Element, Length, Padding};
use seon_ui::{color, mix, over, palette, radius, Look};

use crate::Message;

/// 사이드바: 오른쪽에 얇은 선
pub fn sidebar<'a>(items: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let line = rule::vertical(1).style(|t| rule::Style { color: color(palette(t).hairline), radius: 0.0.into(), fill_mode: rule::FillMode::Full, snap: true });
    row![container(items).padding([12, 10]).width(219).height(Length::Fill), line].into()
}

/// 목록 항목 (`.nav`): 높이 36 알약, 선택되면 강조 배경이 부드럽게 들어온다
pub fn nav_item<'a>(icon: &'static str, label: &'a str, selected: bool, msg: Message) -> Element<'a, Message> {
    let glyph = svg(svg::Handle::from_memory(icon.as_bytes())).width(18).height(18).style(move |t, _| {
        let p = palette(t);
        svg::Style { color: Some(color(if selected { p.on_primary_container } else { p.on_surface_variant })) }
    });
    let weight = if selected { font::Weight::Semibold } else { font::Weight::Medium };
    let label = text(label).size(seon_theme::font::BODY).font(seon_theme::font::weight(weight));
    seon_ui::surface(row![glyph, label].spacing(12).align_y(Alignment::Center), |p, s| {
        let bg = mix(iced::Color::TRANSPARENT, color(p.primary_container), s.on);
        let fg = mix(color(p.on_surface_variant), color(p.on_primary_container), s.on);
        Look::new(over(over(bg, p.hover, s.hover * (1.0 - s.on)), p.pressed, s.press), fg).radius(radius::FULL)
    })
    .selected(selected)
    .on_press(msg)
    .padding([0, 14])
    .height(36)
    .width(Length::Fill)
    .into()
}

/// 묶음: 작은 제목 + 그 아래 카드
pub fn group<'a>(title: &'a str, card: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![container(seon_ui::section(title)).padding(Padding::ZERO.top(10)), card.into()].spacing(8).into()
}

/// 묶음 여러 개
pub fn groups<'a>(items: impl IntoIterator<Item = Element<'a, Message>>) -> Element<'a, Message> {
    column(items).spacing(8).into()
}
