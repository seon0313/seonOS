//! 설정 앱. 왼쪽 = 섹션 목록, 오른쪽 = 고른 섹션. 섹션 하나 = sections/ 의 파일 하나.
//! `seon-settings display` 처럼 섹션 이름(`Section::id`)을 주면 그 화면으로 연다 (런처의 설정 찾기).
//! 값을 바꾸면 바로 저장 → 컴포지터·패널·독이 곧바로 따라온다. 제어센터에서 바꾼 것도 이 창에 바로 반영된다.

mod sections;
mod thumb;
mod ui;

use iced::futures::channel::mpsc;
use iced::widget::{column, container, row, scrollable};
use iced::{Element, Length, Subscription};
use seon_config::Settings;
use seon_theme::font;

#[derive(Debug, Clone)]
pub enum Message {
    /// 어떤 섹션이든 바뀐 설정 전체를 보낸다
    Changed(Settings),
    /// 다른 곳(제어센터 등)에서 설정이 바뀜
    Outside(Settings),
    /// 왼쪽 목록에서 섹션 선택
    Page(usize),
}

struct App {
    settings: Settings,
    page: usize,
}

fn main() -> iced::Result {
    let settings = Settings::load();
    seon_ui::motion::set_enabled(settings.animations);
    let page = std::env::args().nth(1).and_then(|id| sections::ALL.iter().position(|s| s.id == id)).unwrap_or(0);
    let mut app = iced::application(move || App { settings: settings.clone(), page }, update, view)
        .title("설정")
        .subscription(|_| {
            Subscription::run(|| {
                let (tx, rx) = mpsc::unbounded();
                seon_config::watch(move |s| tx.unbounded_send(Message::Outside(s)).is_ok());
                rx
            })
        })
        .theme(|a: &App| seon_ui::theme(a.settings.mode))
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
            seon_ui::motion::set_enabled(new.animations);
            app.settings = new;
            if let Err(e) = app.settings.save() {
                eprintln!("설정 저장 실패: {e}");
            }
        }
        Message::Outside(new) => {
            seon_ui::motion::set_enabled(new.animations);
            app.settings = new;
        }
        Message::Page(i) => app.page = i,
    }
}

fn view(app: &App) -> Element<'_, Message> {
    let nav = sections::ALL.iter().enumerate().map(|(i, s)| ui::nav_item(s.icon, s.name, i == app.page, Message::Page(i)));
    let sidebar = ui::sidebar(column(nav).spacing(2));

    let section = &sections::ALL[app.page];
    let page = column![seon_ui::text::headline(section.name).line_height(1.3), (section.view)(&app.settings)].spacing(8);
    let content = scrollable(container(page).padding([20, 28]).width(Length::Fill));

    container(row![sidebar, content])
        .style(|t| {
            let p = seon_ui::palette(t);
            container::Style { background: Some(seon_ui::color(p.surface_1).into()), text_color: Some(seon_ui::color(p.on_surface)), ..Default::default() }
        })
        .into()
}
