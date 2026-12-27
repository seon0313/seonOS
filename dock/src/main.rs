//! 하단 독: 고정된 앱(seon-apps)을 아이콘으로 나열, 클릭하면 실행. 열려 있는 앱 아래엔 점.
//!
//!   geometry.rs - 치수, 커서를 따라 커지는 계산
//!   art.rs      - 아이콘 SVG → 픽셀
//!   bar.rs      - 위젯 (그리기, 마우스, 움직임)
//!   badge.rs    - 설치 앱 아이콘 위의 말풍선과 진행 막대
//!   launcher/   - 런처: 독이 위로 자라며 열린다
//!
//! 표면은 커진 아이콘과 이름표가 들어가게 넉넉하고, 실제 판 모양은 매 프레임 컴포지터에 알린다 (seon-ipc `Shape`).

mod art;
mod badge;
mod bar;
mod geometry;
mod launcher;

use bar::{Bar, SETUP};
use geometry::apps;
use launcher::Catalog;
use seon_apps::installed;
use std::sync::Arc;
use iced::futures::channel::mpsc;
use iced::{Color, Element, Subscription, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use seon_config::Settings as Config;
use seon_theme::dock;

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Launch(usize),
    Config(Config),
    /// 열려 있는 창들의 app_id
    Windows(Vec<String>),
    /// 런처: 컴포지터가 열고 닫음, 자랄 수 있는 높이
    Launcher(bool, f32),
    /// 런처를 열거나 닫아 달라 (독의 아이콘, Esc, 앱을 연 뒤)
    Open(bool),
    /// 런처에서 고른 것을 연다
    Run(usize),
    Catalog(Arc<Catalog>),
    /// 설치 앱: 말풍선, 진행
    Setup(String, Option<f32>),
}

struct Dock {
    config: Config,
    windows: Vec<String>,
    open: bool,
    room: f32,
    catalog: Arc<Catalog>,
    tag: String,
    progress: Option<f32>,
}

fn main() -> Result<(), iced_layershell::Error> {
    let mut app = iced_layershell::application(
        || {
            let config = Config::load();
            seon_ui::motion::set_enabled(config.animations);
            Dock { config, windows: vec![], open: false, room: 0.0, catalog: Default::default(), tag: String::new(), progress: None }
        },
        || "seon-dock".into(),
        update,
        view,
    )
    .theme(|d: &Dock| seon_ui::theme(d.config.mode))
    .style(|d, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: d.config.palette().on_surface.into() })
    .subscription(|_| Subscription::run(events))
    .settings(Settings {
        layer_settings: LayerShellSettings {
            anchor: Anchor::Bottom,
            layer: Layer::Top,
            size: Some((bar::WIDTH as u32, bar::SURFACE_HEIGHT as u32)),
            exclusive_zone: (dock::HEIGHT + dock::MARGIN) as i32,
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

fn update(dock: &mut Dock, msg: Message) -> Task<Message> {
    match msg {
        Message::Launch(SETUP) => seon_ipc::client::send(seon_ipc::Request::Setup(seon_ipc::Setup::Show)),
        Message::Launch(i) => apps()[i].launch(),
        Message::Setup(tag, progress) => (dock.tag, dock.progress) = (tag, progress),
        Message::Config(c) => {
            seon_ui::motion::set_enabled(c.animations);
            let scale = c.scale as f32;
            let redraw = dock.config.scale != c.scale;
            dock.config = c;
            // 아이콘을 새 배율로 다시 그린다
            if redraw {
                return Task::future(async move { Message::Catalog(Arc::new(Catalog::load(scale))) });
            }
        }
        Message::Windows(w) => dock.windows = w,
        Message::Launcher(open, room) => (dock.open, dock.room) = (open, room),
        Message::Open(open) => seon_ipc::client::send(seon_ipc::Request::Launcher(open)),
        Message::Run(i) => {
            // 쓴 횟수도 바뀐다 (찾은 것의 순서)
            let mut catalog = Catalog::clone(&dock.catalog);
            if let Some(item) = catalog.items.get_mut(i) {
                item.launch();
            }
            dock.catalog = Arc::new(catalog);
        }
        Message::Catalog(c) => dock.catalog = c,
        _ => {}
    }
    Task::none()
}

fn view(dock: &Dock) -> Element<'_, Message, Theme> {
    Bar {
        scale: dock.config.scale as f32,
        blur: dock.config.blur,
        running: std::array::from_fn(|i| i == SETUP || apps()[i].is_running(&dock.windows)),
        open: dock.open,
        room: dock.room,
        catalog: dock.catalog.clone(),
        tag: &dock.tag,
        progress: dock.progress,
        on_launch: Message::Launch,
        on_open: Message::Open,
        on_run: Message::Run,
    }
    .into()
}

/// 설정 파일이나 설치된 앱이 바뀌거나 컴포지터가 창 목록을 알려줄 때만 깨어난다
fn events() -> impl iced::futures::Stream<Item = Message> {
    let (tx, rx) = mpsc::unbounded();
    let config = tx.clone();
    let catalog = tx.clone();
    std::thread::spawn(move || {
        let load = move || catalog.unbounded_send(Message::Catalog(Arc::new(Catalog::load(Config::load().scale as f32)))).is_ok();
        load();
        if let Err(e) = installed::watch(load) {
            eprintln!("앱 폴더 감시 실패: {e}");
        }
    });
    seon_config::watch(move |c| config.unbounded_send(Message::Config(c)).is_ok());
    seon_ipc::client::run(vec![], move |event| match event {
        seon_ipc::Event::Windows(w) => tx.unbounded_send(Message::Windows(w)).is_ok(),
        seon_ipc::Event::Setup(seon_ipc::Setup::Dock { tag, progress }) => tx.unbounded_send(Message::Setup(tag, progress)).is_ok(),
        seon_ipc::Event::Launcher { open, room } => tx.unbounded_send(Message::Launcher(open, room)).is_ok(),
        _ => true,
    });
    rx
}
