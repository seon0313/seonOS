use iced::widget::{container, row as hrow};
use iced::{border, Element, Length, Padding};
use seon_config::{Mode, Settings, Wallpaper};
use seon_ui::{card, color, palette, radius, row, segmented, switch};

use crate::{thumb::thumb, ui, Message};

const MODES: &[(Mode, &str)] = &[(Mode::Dark, "어둡게"), (Mode::Light, "밝게")];

pub fn view(s: &Settings) -> Element<'static, Message> {
    let modes = MODES.iter().map(|&(mode, label)| (label.to_string(), s.mode == mode, Message::Changed(Settings { mode, ..s.clone() })));
    let (blur, anim) = (s.clone(), s.clone());
    ui::groups([
        ui::group("색상", card([row("색 모드", None, segmented(modes))])),
        ui::group("배경화면", wallpapers(s)),
        ui::group(
            "효과",
            card([
                row("반투명 블러", Some("상단바·독·메뉴 뒤를 흐리게"), switch(s.blur, move |v| Message::Changed(Settings { blur: v, ..blur.clone() }))),
                row("애니메이션", Some("페이드, 확대 같은 움직임"), switch(s.animations, move |v| Message::Changed(Settings { animations: v, ..anim.clone() }))),
            ]),
        ),
    ])
}

/// 미리보기 한 줄에 셋. 왼쪽 반은 밝을 때, 오른쪽 반은 어두울 때의 그림
fn wallpapers(s: &Settings) -> Element<'static, Message> {
    let rows = Wallpaper::ALL.chunks(3).map(|line| {
        let cells = line.iter().map(|&w| thumb(w, s.wallpaper == w, Message::Changed(Settings { wallpaper: w, ..s.clone() })));
        let empty = (line.len()..3).map(|_| iced::widget::Space::new().width(Length::Fill).into());
        hrow(cells.chain(empty)).spacing(10).into()
    });
    container(iced::widget::column(rows).spacing(10))
        .padding(Padding { top: 13.0, right: 13.0, bottom: 12.0, left: 13.0 })
        .style(|t| container::Style { background: Some(color(palette(t).surface_2).into()), border: border::rounded(radius::LG), ..Default::default() })
        .into()
}
