//! 설정 앱. 섹션 하나 = sections/ 의 파일 하나. 값을 바꾸면 바로 저장 → 컴포지터·패널·독이 1초 안에 반영.

mod sections;

use iced::widget::{column, container, scrollable, text};
use iced::{Element, Length, Theme};
use seon_config::Settings;

#[derive(Debug, Clone)]
pub enum Message {
    /// 어떤 섹션이든 바뀐 설정 전체를 보낸다
    Changed(Settings),
}

fn main() -> iced::Result {
    iced::application(Settings::load, update, view)
        .title("설정")
        .theme(Theme::Dark)
        .window(iced::window::Settings {
            size: (520.0, 420.0).into(),
            platform_specific: iced::window::settings::PlatformSpecific { application_id: "seon-settings".into(), ..Default::default() },
            ..Default::default()
        })
        .run()
}

fn update(settings: &mut Settings, msg: Message) {
    let Message::Changed(new) = msg;
    *settings = new;
    if let Err(e) = settings.save() {
        eprintln!("설정 저장 실패: {e}");
    }
}

fn view(settings: &Settings) -> Element<'_, Message> {
    let cards = sections::ALL.iter().map(|(title, section)| {
        column![text(*title).size(13).color([0.6, 0.6, 0.65]), sections::card(section(settings))].spacing(6).into()
    });
    scrollable(container(column(cards).spacing(20)).padding(24).width(Length::Fill)).into()
}
