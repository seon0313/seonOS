//! 입력창 (`.field`): 높이 36, 모서리 10, 포커스 때 강조 색 테두리 2px.

use iced::widget::{text_input, TextInput};
use iced::Border;

use crate::{alpha, color, radius};

pub fn field<'a, M: Clone + 'a>(placeholder: &str, value: &str, on_input: impl Fn(String) -> M + 'a) -> TextInput<'a, M> {
    text_input(placeholder, value)
        .on_input(on_input)
        .size(seon_theme::font::BODY)
        .padding([10, 12])
        .style(|t, status| {
            let p = crate::palette(t);
            // Disabled = 접히는 중이라 소식을 못 받는 칸. 쓰던 모습 그대로 사라지게
            let focused = matches!(status, text_input::Status::Focused { .. } | text_input::Status::Disabled);
            text_input::Style {
                background: color(p.surface_3).into(),
                border: Border { radius: radius::SM.into(), width: if focused { 2.0 } else { 0.0 }, color: color(p.primary) },
                icon: color(p.on_surface_variant),
                placeholder: color(p.on_surface_variant),
                value: color(p.on_surface),
                selection: alpha(color(p.primary), 0.35),
            }
        })
}

