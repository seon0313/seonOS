//! 하단 독: apps.rs 의 앱을 아이콘으로 나열, 클릭하면 실행.

mod apps;

use std::path::PathBuf;

use apps::{App, APPS, ICON_THEMES};
use iced::widget::{button, container, image, row, svg, text};
use iced::{border, Color, Element, Length, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;

const ICON: f32 = 48.0;
const PAD: f32 = 6.0; // 아이콘 주변 여백
const GAP: f32 = 4.0; // 아이콘 사이
const EDGE: f32 = 8.0; // 독 테두리 안쪽 여백
const MARGIN: i32 = 8; // 화면 아래와의 간격

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Launch(usize),
}

/// 시작할 때 아이콘 파일 경로를 한 번만 찾아둔다
struct Dock {
    icons: Vec<Option<PathBuf>>,
}

fn main() -> Result<(), iced_layershell::Error> {
    let n = APPS.len() as f32;
    let item = ICON + 2.0 * PAD;
    let width = (n * item + (n - 1.0).max(0.0) * GAP + 2.0 * EDGE) as u32;
    let height = (item + 2.0 * EDGE) as u32;

    iced_layershell::application(
        || Dock { icons: APPS.iter().map(|a| find_icon(a.icon)).collect() },
        || "seon-dock".into(),
        update,
        view,
    )
    .theme(Theme::Dark)
    .style(|_, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: Color::WHITE })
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

fn update(_: &mut Dock, msg: Message) -> Task<Message> {
    if let Message::Launch(i) = msg {
        let mut parts = APPS[i].cmd.split_whitespace();
        if let Some(bin) = parts.next() {
            if let Ok(mut child) = std::process::Command::new(bin).args(parts).spawn() {
                std::thread::spawn(move || child.wait()); // 좀비 방지
            }
        }
    }
    Task::none()
}

fn view(dock: &Dock) -> Element<'_, Message, Theme> {
    let items = APPS.iter().zip(&dock.icons).enumerate().map(|(i, (app, path))| {
        button(icon(app, path.as_ref())).padding(PAD).style(button::text).on_press(Message::Launch(i)).into()
    });

    container(row(items).spacing(GAP))
        .padding(EDGE)
        .style(|_| container::Style {
            background: Some(Color::from_rgba8(30, 30, 36, 0.75).into()),
            border: border::rounded(18),
            ..Default::default()
        })
        .into()
}

/// 아이콘 파일 → svg/png, 없으면 앱 이름 첫 글자
fn icon<'a>(app: &App, path: Option<&PathBuf>) -> Element<'a, Message> {
    match path {
        Some(p) if p.extension().is_some_and(|e| e == "svg") => svg(p.clone()).width(ICON).height(ICON).into(),
        Some(p) => image(p.clone()).width(ICON).height(ICON).into(),
        None => container(text(app.name.chars().next().unwrap_or('?')).size(22))
            .center(Length::Fixed(ICON))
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
