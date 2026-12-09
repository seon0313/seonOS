//! 상단 패널: 왼쪽 = 로고, 앱 이름, 앱 메뉴 / 오른쪽 = 상태 표시. 각 요소는 modules/ 의 모듈.

mod menus;
mod modules;
mod ui;

use std::time::{Duration, Instant};

use iced::futures::SinkExt;
use iced::widget::{container, row, Row, Space};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use modules::Module;
use seon_config::Settings as Config;
use seon_ipc::Focus;
use seon_theme::color;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use ui::Fx;

pub const HEIGHT: u32 = 32;

/// 모든 모듈이 같은 메시지를 받고, 필요한 것만 처리한다
#[to_layer_message]
#[derive(Debug, Clone)]
pub enum Message {
    /// 1초마다
    Tick,
    /// 애니메이션 중일 때 매 프레임 (다시 그리기용)
    Frame,
    /// 포커스된 앱이 바뀜 (컴포지터가 알려줌)
    Focus(Focus),
    /// 앱 메뉴를 D-Bus 로 읽어옴: (어느 앱의 메뉴인지, 메뉴 항목)
    MenuLoaded(Focus, Vec<menus::Item>),
    MenuClicked(i32),
}

/// 모듈 + 내용이 마지막으로 바뀐 시각 (페이드 시작점)
struct Slot {
    module: Box<dyn Module>,
    last: String,
    changed: Instant,
}

struct Panel {
    left: Vec<Slot>,
    right: Vec<Slot>,
    config: Config,
}

fn main() -> Result<(), iced_layershell::Error> {
    let slots = |mods: Vec<Box<dyn Module>>| mods.into_iter().map(|module| Slot { module, last: String::new(), changed: Instant::now() }).collect();

    let mut app = iced_layershell::application(
        move || Panel { left: slots(modules::left()), right: slots(modules::right()), config: Config::load() },
        || "seon-panel".into(),
        update,
        view,
    )
    .theme(Theme::Dark)
    .style(|panel, _| iced::theme::Style {
        // 블러가 켜져 있으면 더 투명하게 (뒤는 컴포지터가 흐리게 처리)
        background_color: if panel.config.blur { color::MATERIAL } else { color::MATERIAL_SOLID }.into(),
        text_color: color::ON_SURFACE.into(),
    })
    .subscription(subscription)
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
    .default_font(seon_theme::font::DEFAULT);
    for f in seon_theme::font::FILES {
        app = app.font(*f);
    }
    app.run()
}

fn update(panel: &mut Panel, msg: Message) -> Task<Message> {
    if let Message::Tick = msg {
        panel.config = Config::load();
    }
    let now = Instant::now();
    let tasks = panel.left.iter_mut().chain(&mut panel.right).map(|slot| {
        if let Message::Tick = msg {
            slot.module.tick();
        }
        let task = slot.module.update(&msg);
        // 상태가 바뀌었으면 다시 페이드인
        let state = format!("{:?}", slot.module);
        if state != slot.last {
            slot.last = state;
            slot.changed = now;
        }
        task
    });
    Task::batch(tasks.collect::<Vec<_>>())
}

fn view(panel: &Panel) -> Element<'_, Message, Theme> {
    let anim = panel.config.animations;
    container(row![side(&panel.left, anim), Space::new().width(Length::Fill), side(&panel.right, anim)])
        .padding([0, 10])
        .height(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}

fn side(slots: &[Slot], animations: bool) -> Row<'_, Message> {
    let now = Instant::now();
    let items = slots.iter().filter_map(|s| s.module.view(&Fx { changed: s.changed, now, enabled: animations }));
    row(items).spacing(6).align_y(Alignment::Center)
}

fn subscription(panel: &Panel) -> Subscription<Message> {
    let now = Instant::now();
    let animating = panel.config.animations && panel.left.iter().chain(&panel.right).any(|s| Fx::animating(s.changed, now));
    Subscription::batch([
        iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
        Subscription::run(focus_events),
        if animating { iced::time::every(Duration::from_millis(16)).map(|_| Message::Frame) } else { Subscription::none() },
    ])
}

/// 컴포지터 IPC 소켓에서 포커스 이벤트 수신. 끊기면 1초 후 재접속.
/// 접속하면 "앱 메뉴는 패널이 띄움"을 알려서, 앱이 창 안 메뉴바를 숨기게 한다
fn focus_events() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(8, async |mut tx| loop {
        if let Ok(mut stream) = tokio::net::UnixStream::connect(seon_ipc::socket_path()).await {
            let _ = stream.write_all(seon_ipc::SHOWS_MENU.as_bytes()).await;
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
