//! 칩: 켜고 끄는 작은 선택 (`.chip`). 켜지면 채워지고 체크 표시.

use iced::widget::{row, svg, text};
use iced::{font, Alignment, Color, Element};

use crate::{color, mix, over, surface, Surface};

const CHECK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

pub fn chip<'a, M: Clone + 'a>(label: impl text::IntoFragment<'a>, on: bool, msg: M) -> Surface<'a, M> {
    let label = text(label).size(seon_theme::font::BODY).font(seon_theme::font::weight(font::Weight::Medium));
    let mut content = row![].spacing(6).align_y(Alignment::Center);
    if on {
        let check = svg(svg::Handle::from_memory(CHECK.as_bytes())).width(14).height(14).style(|t, _| svg::Style { color: Some(color(crate::palette(t).on_secondary_container)) });
        content = content.push(check);
    }
    let content: Element<'a, M> = content.push(label).into();
    surface(content, |p, s| {
        let bg = over(mix(Color::TRANSPARENT, color(p.secondary_container), s.on), p.hover, s.hover);
        let fg = mix(color(p.on_surface_variant), color(p.on_secondary_container), s.on);
        let line = crate::alpha(color(p.outline), 1.0 - s.on);
        crate::Look::new(bg, fg).radius(seon_theme::radius::XS).outline(1.0, line)
    })
    .selected(on)
    .on_press(msg)
    .padding([0, 12])
    .height(28)
}
