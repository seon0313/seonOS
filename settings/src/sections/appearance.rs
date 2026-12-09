use iced::widget::toggler;
use iced::Element;
use seon_config::Settings;

use super::setting_row;
use crate::Message;

pub fn view(s: &Settings) -> Vec<Element<'static, Message>> {
    let (blur, anim) = (s.clone(), s.clone());
    vec![
        setting_row(
            "반투명 블러",
            "상단바·독·런처 뒤를 흐리게",
            toggler(s.blur).on_toggle(move |v| Message::Changed(Settings { blur: v, ..blur.clone() })),
        ),
        setting_row(
            "애니메이션",
            "페이드, 확대 같은 움직임",
            toggler(s.animations).on_toggle(move |v| Message::Changed(Settings { animations: v, ..anim.clone() })),
        ),
    ]
}
