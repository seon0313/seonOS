//! 상단 패널: 왼쪽 = 로고, 앱 이름, 앱 메뉴 / 오른쪽 = 상태 표시. 각 요소는 modules/ 의 모듈.
//! 앱 메뉴를 누르면 dropdown.rs 가 그 아래에 메뉴 창(레이어 표면)을 띄운다.

mod dropdown;
mod menus;
mod modules;
mod ui;

use std::time::{Duration, Instant};

use iced::futures::SinkExt;
use iced::widget::{column, container, row, rule, Row, Space};
use dropdown::Dropdown;
use iced::{keyboard, window, Alignment, Element, Event, Length, Subscription, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use modules::Module;
use seon_config::Settings as Config;
use seon_ipc::{Focus, MenuAddress};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use ui::Fx;

pub const HEIGHT: u32 = 32;

/// 모든 모듈이 같은 메시지를 받고, 필요한 것만 처리한다
#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    /// 1초마다
    Tick,
    /// 애니메이션 중일 때 매 프레임 (다시 그리기용)
    Frame,
    /// 포커스된 앱이 바뀜 (컴포지터가 알려줌)
    Focus(Focus),
    /// 앱 메뉴를 D-Bus 로 읽어옴: (어느 앱의 메뉴인지, 최상위 항목)
    MenuLoaded(Focus, Vec<menus::Top>),
    /// 최상위 항목을 누름: (몇 번째, 항목 왼쪽 x)
    MenuClicked(usize, f32),
    /// 펼칠 내용을 읽어옴
    MenuOpened(usize, f32, MenuAddress, Vec<menus::Entry>),
    MenuActivate(menus::Action),
    /// 메뉴 창이 포커스를 잃거나 Esc
    MenuDismiss(window::Id),
}

/// 모듈 + 내용이 마지막으로 바뀐 시각 (페이드 시작점)
struct Slot {
    module: Box<dyn Module>,
    last: String,
    changed: Instant,
}

struct Panel {
    left: Vec<Slot>,
    /// 와이파이·배터리 (한 알약)
    status: Vec<Slot>,
    right: Vec<Slot>,
    config: Config,
    dropdown: Option<Dropdown>,
}

impl Panel {
    fn slots(&mut self) -> impl Iterator<Item = &mut Slot> {
        self.left.iter_mut().chain(&mut self.status).chain(&mut self.right)
    }
}

fn main() -> Result<(), iced_layershell::Error> {
    let slots = |mods: Vec<Box<dyn Module>>| mods.into_iter().map(|module| Slot { module, last: String::new(), changed: Instant::now() }).collect();

    let mut app = iced_layershell::daemon(
        move || {
            let config = Config::load();
            seon_ui::motion::set_enabled(config.animations);
            Panel { left: slots(modules::left()), status: slots(modules::status()), right: slots(modules::right()), config, dropdown: None }
        },
        || "seon-panel".into(),
        update,
        view,
    )
    .theme(|panel: &Panel, _| seon_ui::theme(panel.config.mode))
    // 지우기 색은 투명으로: 반투명 재질은 위젯으로 칠해야 컴포지터가 기대하는 premultiplied 알파가 된다
    .style(|panel, _| iced::theme::Style { background_color: iced::Color::TRANSPARENT, text_color: panel.config.palette().on_surface.into() })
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
    // 메뉴 창 열기/닫기/실행은 여기서, 나머지는 모듈로
    match msg {
        // 펼쳐진 항목을 다시 누르면 닫기
        Message::MenuClicked(i, _) if panel.dropdown.as_ref().is_some_and(|d| d.index == i) => return close_menu(panel),
        Message::MenuOpened(i, x, addr, entries) => {
            let close = close_menu(panel);
            let (dropdown, open) = Dropdown::open(i, x, addr, entries);
            panel.dropdown = Some(dropdown);
            return Task::batch([close, open]);
        }
        Message::MenuActivate(action) => {
            let run = panel.dropdown.as_ref().map_or(Task::none(), |d| d.activate(action));
            return Task::batch([close_menu(panel), run]);
        }
        Message::MenuDismiss(id) if panel.dropdown.as_ref().is_some_and(|d| d.id == id) => return close_menu(panel),
        Message::MenuDismiss(_) => return Task::none(),
        _ => {}
    }
    if let Message::Tick = msg {
        panel.config = Config::load();
        seon_ui::motion::set_enabled(panel.config.animations);
    }
    let now = Instant::now();
    let tasks = panel.slots().map(|slot| {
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

fn close_menu(panel: &mut Panel) -> Task<Message> {
    panel.dropdown.take().map_or(Task::none(), |d| d.close())
}

fn view(panel: &Panel, id: window::Id) -> Element<'_, Message, Theme> {
    match &panel.dropdown {
        Some(d) if d.id == id => d.view(),
        _ => bar(panel),
    }
}

fn bar(panel: &Panel) -> Element<'_, Message, Theme> {
    let bar = row![
        side(panel, &panel.left),
        Space::new().width(Length::Fill),
        ui::group(side(panel, &panel.status)),
        side(panel, &panel.right)
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    // 아래쪽 얇은 선 (`.panel` 의 border-bottom)
    let line = rule::horizontal(1).style(|t| rule::Style {
        color: seon_ui::color(seon_ui::palette(t).hairline),
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    });
    let p = panel.config.palette();
    // 블러가 켜져 있으면 재질(반투명), 아니면 거의 불투명 (뒤는 컴포지터가 흐리게 처리)
    let material = if panel.config.blur { p.material } else { p.material_solid };
    container(column![container(bar).padding([0, 10]).height(Length::Fill).align_y(Alignment::Center), line])
        .style(move |_| container::Style { background: Some(seon_ui::color(material).into()), ..Default::default() })
        .into()
}

fn side<'a>(panel: &Panel, slots: &'a [Slot]) -> Row<'a, Message> {
    let now = Instant::now();
    let open_menu = panel.dropdown.as_ref().map(|d| d.index);
    let fx = |s: &Slot| Fx { changed: s.changed, now, enabled: panel.config.animations, palette: panel.config.palette(), open_menu };
    let items = slots.iter().filter_map(move |s| s.module.view(&fx(s)));
    row(items).spacing(2).align_y(Alignment::Center)
}

fn subscription(panel: &Panel) -> Subscription<Message> {
    let now = Instant::now();
    let animating = panel.config.animations && panel.left.iter().chain(&panel.status).chain(&panel.right).any(|s| Fx::animating(s.changed, now));
    Subscription::batch([
        iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
        Subscription::run(focus_events),
        if animating { iced::time::every(Duration::from_millis(16)).map(|_| Message::Frame) } else { Subscription::none() },
        iced::event::listen_with(dismiss),
    ])
}

/// 메뉴 창이 포커스를 잃거나 Esc 를 누르면 닫기
fn dismiss(event: Event, _: iced::event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Window(window::Event::Unfocused) => Some(Message::MenuDismiss(id)),
        Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. }) => Some(Message::MenuDismiss(id)),
        _ => None,
    }
}

/// 컴포지터 IPC 소켓에서 포커스 이벤트 수신. 끊기면 1초 후 재접속.
/// 접속하면 "앱 메뉴는 패널이 띄움"을 알려서, 앱이 창 안 메뉴바를 숨기게 한다
fn focus_events() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(8, async |mut tx| loop {
        if let Ok(mut stream) = tokio::net::UnixStream::connect(seon_ipc::socket_path()).await {
            let _ = stream.write_all(seon_ipc::SHOWS_MENU.as_bytes()).await;
            let mut lines = tokio::io::BufReader::new(stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                // 메뉴 시험용: SEON_TEST_FOCUS 에 포커스 줄을 넣으면 그 앱이 포커스된 것처럼 (examples/fake_menu.rs)
                let line = std::env::var("SEON_TEST_FOCUS").map(|l| l.replace("\\t", "\t")).unwrap_or(line);
                if let Some(focus) = Focus::from_line(&line) {
                    let _ = tx.send(Message::Focus(focus)).await;
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    })
}
