use seon_config::{Mode, Settings};
use seon_ui::{row, segmented, switch};

use super::Group;
use crate::Message;

const MODES: &[(Mode, &str)] = &[(Mode::Dark, "어둡게"), (Mode::Light, "밝게")];

pub fn view(s: &Settings) -> Vec<Group> {
    let modes = MODES.iter().map(|&(mode, label)| (label.to_string(), s.mode == mode, Message::Changed(Settings { mode, ..s.clone() })));
    let (blur, anim) = (s.clone(), s.clone());
    vec![
        ("테마", vec![row("색 모드", None, segmented(modes))]),
        (
            "효과",
            vec![
                row("반투명 블러", Some("상단바·독·메뉴 뒤를 흐리게"), switch(s.blur, move |v| Message::Changed(Settings { blur: v, ..blur.clone() }))),
                row("애니메이션", Some("페이드, 확대 같은 움직임"), switch(s.animations, move |v| Message::Changed(Settings { animations: v, ..anim.clone() }))),
            ],
        ),
    ]
}
