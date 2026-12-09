use iced::Element;
use seon_config::Settings;

use crate::ui::{setting_row, switch};
use crate::Message;

pub fn view(s: &Settings) -> Vec<Element<'static, Message>> {
    let (blur, anim) = (s.clone(), s.clone());
    vec![
        setting_row(
            "반투명 블러",
            "상단바·독·런처 뒤를 흐리게",
            switch(s.blur, move |v| Message::Changed(Settings { blur: v, ..blur.clone() })),
        ),
        setting_row(
            "애니메이션",
            "페이드 같은 움직임",
            switch(s.animations, move |v| Message::Changed(Settings { animations: v, ..anim.clone() })),
        ),
    ]
}
