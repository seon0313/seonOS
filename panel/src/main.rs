//! 상단 패널: 왼쪽 = 로고, 앱 이름, 앱 메뉴 / 오른쪽 = 상태 표시. 각 요소는 modules/ 의 모듈.

mod dbusmenu;
mod modules;

use std::time::Duration;

use iced::futures::SinkExt;
use iced::widget::{container, row, Row, Space};
use iced::{Alignment, Color, Element, Length, Subscription, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use modules::Module;
use seon_ipc::Focus;
use tokio::io::AsyncBufReadExt;

pub const HEIGHT: u32 = 28;

/// 모든 모듈이 같은 메시지를 받고, 필요한 것만 처리한다
#[to_layer_message]
#[derive(Debug, Clone)]
pub enum Message {
    /// 1초마다
    Tick,
    /// 포커스된 앱이 바뀜 (컴포지터가 알려줌)
    Focus(Focus),
    /// 앱 메뉴를 D-Bus 로 읽어옴: (어느 앱의 메뉴인지, 메뉴 항목)
    MenuLoaded(Focus, Vec<dbusmenu::Item>),
    MenuClicked(i32),
}

struct Panel {
    left: Vec<Box<dyn Module>>,
    right: Vec<Box<dyn Module>>,
}

fn main() -> Result<(), iced_layershell::Error> {
    iced_layershell::application(
        || Panel { left: modules::left(), right: modules::right() },
        || "seon-panel".into(),
        update,
        view,
    )
    .theme(Theme::Dark)
    .style(|_, _| iced::theme::Style { background_color: Color::from_rgba8(20, 20, 24, 0.85), text_color: Color::WHITE })
    .subscription(|_| {
        Subscription::batch([
            iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
            Subscription::run(focus_events),
        ])
    })
    .settings(Settings {
        layer_settings: LayerShellSettings {
            anchor: Anchor::Top | Anchor::Left | Anchor::Right,
            layer: Layer::Top,
            size: Some((0, HEIGHT)),
            exclusive_zone: HEIGHT as i32,
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        },
        ..Default::default()
    })
    .run()
}

fn update(panel: &mut Panel, msg: Message) -> Task<Message> {
    let modules = panel.left.iter_mut().chain(&mut panel.right);
    Task::batch(modules.map(|m| {
        if let Message::Tick = msg {
            m.tick();
        }
        m.update(&msg)
    }))
}

fn view(panel: &Panel) -> Element<'_, Message, Theme> {
    container(row![side(&panel.left), Space::new().width(Length::Fill), side(&panel.right)])
        .padding([0, 12])
        .height(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}

fn side(mods: &[Box<dyn Module>]) -> Row<'_, Message> {
    row(mods.iter().filter_map(|m| m.view())).spacing(14).align_y(Alignment::Center)
}

/// 컴포지터 IPC 소켓에서 포커스 이벤트 수신. 끊기면 1초 후 재접속
fn focus_events() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(8, async |mut tx| loop {
        if let Ok(stream) = tokio::net::UnixStream::connect(seon_ipc::socket_path()).await {
            let mut lines = tokio::io::BufReader::new(stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(focus) = Focus::from_line(&line) {
                    let _ = tx.send(Message::Focus(focus)).await;
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    })
}
