//! 설정 앱만 쓰는 부품: 왼쪽 목록(사이드바)과 그 항목. 나머지는 전부 seon-ui.

use iced::widget::{container, row, svg, text};
use iced::{font, Alignment, Border, Element, Length};
use seon_ui::{color, mix, over, palette, radius, Look};

use crate::Message;

/// 사이드바: 재질 배경 + 오른쪽 얇은 선 (`.sidebar`)
pub fn sidebar<'a>(items: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(items)
        .padding([12, 10])
        .width(220)
        .height(Length::Fill)
        .style(|t| {
            let p = palette(t);
            container::Style {
                background: Some(over(color(p.surface_1), p.material_solid, 1.0).into()),
                border: Border { color: color(p.hairline), width: 1.0, radius: 0.0.into() },
                ..Default::default()
            }
        })
        .into()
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
