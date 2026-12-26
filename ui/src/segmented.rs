//! 세그먼트: 여러 선택지 중 하나 (`.segmented`). 알약 안의 알약, 선택은 부드럽게 바뀐다.

use iced::widget::{container, row, text};
use iced::{border, font, Element, Length};

use crate::{color, mix, over, radius, surface};

/// options: (이름, 선택됨, 눌렀을 때 메시지)
pub fn segmented<'a, M: Clone + 'a>(options: impl IntoIterator<Item = (String, bool, M)>) -> Element<'a, M> {
    build(options, Length::Shrink)
}

/// 폭을 꽉 채우고 칸을 똑같이 나눈다
pub fn segmented_wide<'a, M: Clone + 'a>(options: impl IntoIterator<Item = (String, bool, M)>) -> Element<'a, M> {
    build(options, Length::Fill)
}

fn build<'a, M: Clone + 'a>(options: impl IntoIterator<Item = (String, bool, M)>, width: Length) -> Element<'a, M> {
    let items = options.into_iter().map(|(label, on, msg)| {
        let weight = if on { font::Weight::Semibold } else { font::Weight::Medium };
        let label: Element<'a, M> = text(label).size(seon_theme::font::BODY).font(seon_theme::font::weight(weight)).into();
        surface(label, |p, s| {
            let bg = mix(iced::Color::TRANSPARENT, color(p.primary_container), s.on);
            let fg = mix(color(p.on_surface_variant), color(p.on_primary_container), s.on);
            crate::Look::new(over(bg, p.hover, s.hover * (1.0 - s.on)), fg).radius(radius::FULL)
        })
        .selected(on)
        .on_press(msg)
        .padding([0, 14])
        .height(26)
        .width(width)
        .center_x()
        .into()
    });
    container(row(items).spacing(2))
        .padding(3)
        .style(|t| container::Style { background: Some(color(crate::palette(t).surface_3).into()), border: border::rounded(radius::FULL), ..Default::default() })
        .into()
}
