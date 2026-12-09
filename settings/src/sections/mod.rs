//! 설정 섹션. 새 섹션 = 파일 하나 + ALL 에 한 줄.
//! 섹션은 현재 설정을 받아 화면을 그리고, 바뀌면 Message::Changed(새 설정)을 보낸다.

mod appearance;
mod display;
mod windows;

use iced::widget::{column, container, row, text, Space};
use iced::{border, Alignment, Element, Length};
use seon_config::Settings;

use crate::Message;

type Section = fn(&Settings) -> Vec<Element<'static, Message>>;

pub const ALL: &[(&str, Section)] = &[("모양", appearance::view), ("창", windows::view), ("디스플레이", display::view)];

/// 둥근 카드에 행들을 담는다
pub fn card(rows: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    container(column(rows).spacing(14))
        .padding(16)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(iced::Color::from_rgb8(40, 40, 46).into()),
            border: border::rounded(12),
            ..Default::default()
        })
        .into()
}

/// 왼쪽 이름 + 설명, 오른쪽 컨트롤
pub fn setting_row<'a>(label: &'a str, hint: &'a str, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let left = column![text(label).size(14), text(hint).size(12).color([0.6, 0.6, 0.65])].spacing(2);
    row![left, Space::new().width(Length::Fill), control.into()].align_y(Alignment::Center).into()
}
