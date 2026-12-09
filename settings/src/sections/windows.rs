use iced::widget::{button, row, text};
use iced::Element;
use seon_config::{ButtonSide, Settings};

use super::setting_row;
use crate::Message;

const SIDES: &[(ButtonSide, &str)] = &[(ButtonSide::Left, "왼쪽 (macOS)"), (ButtonSide::Right, "오른쪽 (Windows)")];

pub fn view(s: &Settings) -> Vec<Element<'static, Message>> {
    let buttons = SIDES.iter().map(|&(buttons, label)| {
        let style = if s.buttons == buttons { button::primary } else { button::secondary };
        button(text(label).size(13)).style(style).on_press(Message::Changed(Settings { buttons, ..s.clone() })).into()
    });
    vec![setting_row("창 버튼 위치", "닫기·최소화·최대화 버튼", row(buttons).spacing(6))]
}
