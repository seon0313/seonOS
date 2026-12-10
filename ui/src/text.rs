//! 글자 단계 (design 시트의 "글자"): Display 34 / Headline 22 / Title 15 / Body 13 / Caption 11

use iced::widget::{text, Text};
use iced::font;

use crate::color;

fn styled<'a>(s: impl text::IntoFragment<'a>, size: f32, weight: font::Weight) -> Text<'a> {
    text(s).size(size).font(seon_theme::font::weight(weight))
}

pub fn display<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, 34.0, font::Weight::Bold)
}
pub fn headline<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, seon_theme::font::HEADLINE, font::Weight::Bold)
}
pub fn title<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, seon_theme::font::TITLE, font::Weight::Semibold)
}
pub fn body<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, seon_theme::font::BODY, font::Weight::Normal)
}
/// 보조 설명 (흐린 색)
pub fn caption<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, seon_theme::font::CAPTION, font::Weight::Normal).style(|t| text::Style { color: Some(color(crate::palette(t).on_surface_variant)) })
}
/// 구역 제목 (12, 굵게, 흐린 색)
pub fn label<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    styled(s, 12.0, font::Weight::Semibold).style(|t| text::Style { color: Some(color(crate::palette(t).on_surface_variant)) })
}
