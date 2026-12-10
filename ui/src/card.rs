//! 목록 카드 (`.card`, `.row`): 둥근 카드(20) 안에 행들, 행 사이 얇은 선.

use iced::widget::{column, container, row as hrow, rule, text, Column, Space};
use iced::{border, font, Alignment, Element, Length};

use crate::{color, radius};

/// 카드: 행들을 담고 사이에 구분선
pub fn card<'a, M: 'a>(rows: impl IntoIterator<Item = Element<'a, M>>) -> Element<'a, M> {
    let mut items: Column<'a, M> = column![];
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            items = items.push(rule::horizontal(1).style(|t| rule::Style {
                color: color(crate::palette(t).hairline),
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }));
        }
        items = items.push(r);
    }
    container(items)
        .padding([6, 16])
        .width(Length::Fill)
        .style(|t| container::Style { background: Some(color(crate::palette(t).surface_2).into()), border: border::rounded(radius::LG), ..Default::default() })
        .into()
}

/// 행: 왼쪽 이름(+설명), 오른쪽 컨트롤. 높이 최소 52
pub fn row<'a, M: 'a>(label: impl text::IntoFragment<'a>, hint: Option<&'a str>, control: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let mut left = column![text(label).size(seon_theme::font::BODY).font(seon_theme::font::weight(font::Weight::Medium))].spacing(2);
    if let Some(h) = hint {
        left = left.push(text(h).size(12).style(|t| text::Style { color: Some(color(crate::palette(t).on_surface_variant)) }));
    }
    container(hrow![left, Space::new().width(Length::Fill), control.into()].spacing(12).align_y(Alignment::Center))
        .height(Length::Shrink)
        .padding([8, 0])
        .center_y(52)
        .into()
}

/// 구역 제목 (카드 위 작은 회색 글자)
pub fn section<'a, M: 'a>(title: impl text::IntoFragment<'a>) -> Element<'a, M> {
    container(crate::text::label(title)).padding([0, 4]).into()
}
