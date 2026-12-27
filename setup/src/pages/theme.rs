//! 테마 선택: 색 모드와 배경. 고르면 뒤의 화면이 바로 바뀐다.

use iced::widget::{column, container, row};
use iced::{Alignment, Color, Length};
use seon_config::{Mode, Wallpaper};
use seon_ui::{color, surface, Look};

use crate::look::{say, Shade, W};
use crate::parts::{at, choice, halves, head, page, El};
use crate::{Message, Setup};

pub fn view(s: &Setup) -> El<'_> {
    let modes = [(Mode::Dark, "어둡게"), (Mode::Light, "밝게")].map(|(m, name)| (name.to_string(), s.config.mode == m, Message::Mode(m)));
    let walls = Wallpaper::ALL.iter().map(|w| {
        let on = s.config.wallpaper == *w;
        let picture = surface(halves(*w, 196, 122, 13), |p, s| {
            let ring = seon_ui::alpha(color(p.primary), s.on);
            Look::new(Color::TRANSPARENT, color(p.on_surface)).radius(18.0).outline(2.0, ring)
        });
        let picture = picture.selected(on).on_press(Message::Wallpaper(*w)).padding(5);
        let name = say(w.name(), 13.0, if on { W::Semibold } else { W::Medium });
        let name = if on { name } else { name.quiet() };
        column![picture, name].spacing(8).align_x(Alignment::Center).into()
    });
    let content = column![choice(modes, 26.0), row(walls).spacing(14)].spacing(36).align_x(Alignment::Center);
    page([head("테마 선택", "나중에 설정에서 변경할 수 있습니다."), at(0.0, 144.0, 860.0, container(content).center_x(Length::Fill))])
}
