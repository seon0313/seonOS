//! 버튼: 알약 모양, 높이 32 (`.btn`). 종류 4가지 + 호버/누름 상태 레이어.

use iced::widget::text;
use iced::{font, Color, Element};

use crate::{color, over, radius, surface, Look, Surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 가장 중요한 동작 (강조 색 채움)
    Filled,
    /// 보조 동작 (은은한 채움)
    Tonal,
    /// 테두리만
    Outlined,
    /// 글자만
    Text,
}

pub const HEIGHT: f32 = 32.0;

pub fn button<'a, M: Clone + 'a>(label: impl text::IntoFragment<'a>, kind: Kind) -> Surface<'a, M> {
    let label: Element<'a, M> = text(label).size(seon_theme::font::BODY).font(seon_theme::font::weight(font::Weight::Semibold)).into();
    let pad = if kind == Kind::Text { 10 } else { 16 };
    surface(label, move |p, s| {
        // 상태 레이어: 호버 8%, 누름 12%
        let layer = |base: Color| over(over(base, p.hover, s.hover * (1.0 - s.press)), p.pressed, s.press);
        let look = match kind {
            Kind::Filled => Look::new(layer(color(p.primary)), color(p.on_primary)),
            Kind::Tonal => Look::new(layer(color(p.secondary_container)), color(p.on_secondary_container)),
            Kind::Outlined => Look::new(layer(Color::TRANSPARENT), color(p.primary)).outline(1.0, color(p.outline)),
            Kind::Text => Look::new(layer(Color::TRANSPARENT), color(p.primary)),
        };
        let look = look.radius(radius::FULL);
        let k = 0.38 + 0.62 * s.enabled;
        Look { text: crate::alpha(look.text, k), background: crate::alpha(look.background, k), ..look }
    })
    .padding([0, pad])
    .height(HEIGHT)
}
