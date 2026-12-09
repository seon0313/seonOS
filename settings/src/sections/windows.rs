use iced::Element;
use seon_config::{ButtonSide, Settings};

use crate::ui::{segmented, setting_row};
use crate::Message;

const SIDES: &[(ButtonSide, &str)] = &[(ButtonSide::Left, "왼쪽 (macOS)"), (ButtonSide::Right, "오른쪽 (Windows)")];

pub fn view(s: &Settings) -> Vec<Element<'static, Message>> {
    let options = SIDES.iter().map(|&(buttons, label)| (label.to_string(), s.buttons == buttons, Message::Changed(Settings { buttons, ..s.clone() })));
    vec![setting_row("창 버튼 위치", "닫기·최소화·최대화 버튼", segmented(options))]
}
