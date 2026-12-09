//! 하단 독: apps.rs 의 앱을 아이콘으로 나열, 클릭하면 실행. 마우스를 올리면 아이콘이 커진다.

mod apps;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use apps::{App, APPS, ICON_THEMES};
use iced::widget::{button, container, image, mouse_area, row, svg, text};
use iced::{border, Color, Element, Length, Subscription, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use seon_anim::{preset, Animation};
use seon_config::Settings as Config;

const ICON: f32 = 48.0;
/// 호버 시 커지는 양 (칸 크기는 그대로, 여백을 줄여서 커짐)
const GROW: f32 = 8.0;
const PAD: f32 = 6.0; // 아이콘 주변 여백
const GAP: f32 = 4.0; // 아이콘 사이
const EDGE: f32 = 8.0; // 독 테두리 안쪽 여백
const MARGIN: i32 = 8; // 화면 아래와의 간격

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Launch(usize),
    Hover(usize, bool),
    Frame,
    Tick,
}

struct Dock {
    /// 시작할 때 아이콘 파일 경로를 한 번만 찾아둔다
    icons: Vec<Option<PathBuf>>,
    /// 앱마다 호버 정도 0 → 1
    hover: Vec<Animation>,
    config: Config,
}

fn main() -> Result<(), iced_layershell::Error> {
    let n = APPS.len() as f32;
    let item = ICON + 2.0 * PAD;
    let width = (n * item + (n - 1.0).max(0.0) * GAP + 2.0 * EDGE) as u32;
    let height = (item + 2.0 * EDGE) as u32;

    iced_layershell::application(
        || Dock {
            icons: APPS.iter().map(|a| find_icon(a.icon)).collect(),
            hover: APPS.iter().map(|_| Animation::new(0.0, 0.0, preset::MICRO)).collect(),
            config: Config::load(),
        },
        || "seon-dock".into(),
        update,
        view,
    )
    .theme(Theme::Dark)
    .style(|_, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: Color::WHITE })
    .subscription(subscription)
    .settings(Settings {
        layer_settings: LayerShellSettings {
            anchor: Anchor::Bottom,
            layer: Layer::Top,
            size: Some((width, height)),
            margin: (0, 0, MARGIN, 0),
            exclusive_zone: height as i32,
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        },
        ..Default::default()
    })
    .run()
}

fn update(dock: &mut Dock, msg: Message) -> Task<Message> {
    match msg {
        Message::Launch(i) => {
            let mut parts = APPS[i].cmd.split_whitespace();
            if let Some(bin) = parts.next() {
                // 같은 폴더의 seonOS 프로그램(seon-settings 등) 우선
                let local = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(bin))).filter(|p| p.exists());
                let bin = local.map_or(bin.into(), |p| p.into_os_string());
                if let Ok(mut child) = std::process::Command::new(bin).args(parts).spawn() {
                    std::thread::spawn(move || child.wait()); // 좀비 방지
                }
            }
        }
        Message::Hover(i, on) => dock.hover[i].retarget(if on { 1.0 } else { 0.0 }, Instant::now()),
        Message::Tick => dock.config = Config::load(),
        _ => {}
    }
    Task::none()
}

fn view(dock: &Dock) -> Element<'_, Message, Theme> {
    let now = Instant::now();
    let items = APPS.iter().zip(&dock.icons).enumerate().map(|(i, (app, path))| {
        let t = if dock.config.animations { dock.hover[i].value(now) as f32 } else { dock.hover[i].to as f32 };
        let size = ICON + GROW * t;
        let pad = PAD - GROW * t / 2.0;
        let b = button(icon(app, path.as_ref(), size)).padding(pad).style(button::text).on_press(Message::Launch(i));
        mouse_area(b).on_enter(Message::Hover(i, true)).on_exit(Message::Hover(i, false)).into()
    });

    let alpha = if dock.config.blur { 0.45 } else { 0.85 };
    container(row(items).spacing(GAP))
        .padding(EDGE)
        .style(move |_| container::Style {
            background: Some(Color::from_rgba8(30, 30, 36, alpha).into()),
            border: border::rounded(18),
            ..Default::default()
        })
        .into()
}

fn subscription(dock: &Dock) -> Subscription<Message> {
    let animating = dock.hover.iter().any(|a| !a.is_done(Instant::now()));
    Subscription::batch([
        iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
        if animating { iced::time::every(Duration::from_millis(16)).map(|_| Message::Frame) } else { Subscription::none() },
    ])
}

/// 아이콘 파일 → svg/png, 없으면 앱 이름 첫 글자
fn icon<'a>(app: &App, path: Option<&PathBuf>, size: f32) -> Element<'a, Message> {
    match path {
        Some(p) if p.extension().is_some_and(|e| e == "svg") => svg(p.clone()).width(size).height(size).into(),
        Some(p) => image(p.clone()).width(size).height(size).into(),
        None => container(text(app.name.chars().next().unwrap_or('?')).size(size * 0.45))
            .center(Length::Fixed(size))
            .style(|_| container::Style {
                background: Some(Color::from_rgba8(80, 80, 96, 1.0).into()),
                border: border::rounded(12),
                ..Default::default()
            })
            .into(),
    }
}

fn find_icon(name: &str) -> Option<PathBuf> {
    ICON_THEMES.iter().find_map(|t| freedesktop_icons::lookup(name).with_theme(t).with_size(48).find())
}
