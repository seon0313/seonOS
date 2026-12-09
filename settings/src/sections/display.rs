use iced::widget::{button, row, text};
use iced::Element;
use seon_config::Settings;

use super::setting_row;
use crate::Message;

const SCALES: &[f64] = &[1.0, 1.25, 1.5, 2.0];

pub fn view(s: &Settings) -> Vec<Element<'static, Message>> {
    let buttons = SCALES.iter().map(|&scale| {
        let style = if s.scale == scale { button::primary } else { button::secondary };
        button(text(format!("{}%", (scale * 100.0) as u32)).size(13))
            .style(style)
            .on_press(Message::Changed(Settings { scale, ..s.clone() }))
            .into()
    });
    vec![setting_row("화면 배율", "HiDPI 화면에서 글자와 UI 크기", row(buttons).spacing(6))]
}
