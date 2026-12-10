use seon_config::{ButtonSide, Settings};
use seon_ui::{row, segmented};

use super::Group;
use crate::Message;

const SIDES: &[(ButtonSide, &str)] = &[(ButtonSide::Left, "왼쪽 (macOS)"), (ButtonSide::Right, "오른쪽 (Windows)")];

pub fn view(s: &Settings) -> Vec<Group> {
    let options = SIDES.iter().map(|&(buttons, label)| (label.to_string(), s.buttons == buttons, Message::Changed(Settings { buttons, ..s.clone() })));
    vec![("제목 막대", vec![row("창 버튼 위치", Some("닫기·최소화·최대화 버튼"), segmented(options))])]
}
