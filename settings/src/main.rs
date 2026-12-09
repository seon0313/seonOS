//! 설정 앱. 왼쪽 = 섹션 목록, 오른쪽 = 고른 섹션. 섹션 하나 = sections/ 의 파일 하나.
//! 값을 바꾸면 바로 저장 → 컴포지터·패널·독이 1초 안에 반영.

mod sections;
mod ui;

use iced::widget::{column, container, row, scrollable, text};
use iced::{Element, Length, Theme};
use seon_config::Settings;
use seon_theme::{color, font};

#[derive(Debug, Clone)]
pub enum Message {
    /// 어떤 섹션이든 바뀐 설정 전체를 보낸다
    Changed(Settings),
    /// 왼쪽 목록에서 섹션 선택
    Page(usize),
}

struct App {
    settings: Settings,
    page: usize,
}

fn main() -> iced::Result {
    let mut app = iced::application(|| App { settings: Settings::load(), page: 0 }, update, view)
        .title("설정")
        .theme(|_: &App| ui::theme())
        .window(iced::window::Settings {
            size: (820.0, 560.0).into(),
            platform_specific: iced::window::settings::PlatformSpecific { application_id: "seon-settings".into(), ..Default::default() },
            ..Default::default()
        })
        .default_font(font::DEFAULT);
    for f in font::FILES {
        app = app.font(*f);
    }
    app.run()
}

fn update(app: &mut App, msg: Message) {
    match msg {
        Message::Changed(new) => {
            app.settings = new;
            if let Err(e) = app.settings.save() {
                eprintln!("설정 저장 실패: {e}");
            }
        }
        Message::Page(i) => app.page = i,
    }
}

fn view(app: &App) -> Element<'_, Message, Theme> {
    let nav = sections::ALL.iter().enumerate().map(|(i, s)| ui::nav_item(s.icon, s.name, i == app.page, Message::Page(i)));
    let sidebar = container(column(nav).spacing(2)).padding([12, 10]).width(220).height(Length::Fill).style(|_| ui::sidebar());

    let section = &sections::ALL[app.page];
    let page = column![
        text(section.name).size(font::HEADLINE).font(font::weight(iced::font::Weight::Bold)),
        ui::card((section.view)(&app.settings)),
    ]
    .spacing(16);
    let content = scrollable(container(page).padding([20, 28]).width(Length::Fill));

    container(row![sidebar, content])
        .style(|_| container::Style { background: Some(iced::Color::from(color::SURFACE_1).into()), ..Default::default() })
        .into()
}
