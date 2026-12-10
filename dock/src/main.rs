//! 하단 독: apps.rs 의 앱을 아이콘으로 나열, 클릭하면 실행.
//! 모양(크기, 둥근 정도, 색)은 seon-theme 의 dock/color 값. 바 모서리는 초타원(부드러운 둥근 모서리).

mod apps;

use std::path::PathBuf;
use std::time::Duration;

use apps::{App, APPS, ICON_THEMES};
use iced::widget::{button, container, image, row, stack, svg, text};
use iced::{border, Color, Element, Length, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use seon_config::Settings as Config;
use seon_theme::{dock, radius, superellipse_rect};

const MARGIN: i32 = 12; // 화면 아래와의 간격

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Launch(usize),
    Tick,
}

struct Dock {
    /// 시작할 때 아이콘 파일 경로를 한 번만 찾아둔다
    icons: Vec<Option<PathBuf>>,
    config: Config,
}

fn size() -> (f32, f32) {
    let n = APPS.len() as f32;
    (n * dock::ICON + (n - 1.0).max(0.0) * dock::GAP + 2.0 * dock::PADDING, dock::HEIGHT)
}

fn main() -> Result<(), iced_layershell::Error> {
    let (w, h) = size();
    let mut app = iced_layershell::application(
        || Dock { icons: APPS.iter().map(|a| find_icon(a.icon)).collect(), config: Config::load() },
        || "seon-dock".into(),
        update,
        view,
    )
    .theme(|d: &Dock| seon_ui::theme(d.config.mode))
    .style(|d, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: d.config.palette().on_surface.into() })
    .subscription(|_| iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick))
    .settings(Settings {
        layer_settings: LayerShellSettings {
            anchor: Anchor::Bottom,
            layer: Layer::Top,
            size: Some((w as u32, h as u32)),
            margin: (0, 0, MARGIN, 0),
            exclusive_zone: h as i32,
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
        Message::Launch(i) => launch(APPS[i].cmd),
        Message::Tick => dock.config = Config::load(),
        _ => {}
    }
    Task::none()
}

fn view(dock: &Dock) -> Element<'_, Message, Theme> {
    let items = APPS.iter().zip(&dock.icons).enumerate().map(|(i, (app, path))| {
        button(icon(app, path.as_ref())).padding(0).style(button::text).on_press(Message::Launch(i)).into()
    });
    let icons = container(row(items).spacing(dock::GAP)).padding(dock::PADDING);
    stack![background(&dock.config), icons].into()
}

/// 반투명 바: 초타원 모양 + 얇은 테두리. 뒤 블러와 그림자는 컴포지터가 같은 모양으로 그린다
fn background(config: &Config) -> Element<'static, Message> {
    let (w, h) = size();
    let p = config.palette();
    let fill = if config.blur { p.material } else { p.material_solid };
    // 테두리가 잘리지 않게 0.5px 안쪽
    let d = superellipse_rect(w - 1.0, h - 1.0, dock::RADIUS - 0.5, dock::CORNER);
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}"><path transform="translate(0.5 0.5)" d="{d}" fill="{}" stroke="{}" stroke-width="1"/></svg>"#,
        fill.css(),
        p.hairline.css()
    );
    svg(svg::Handle::from_memory(source.into_bytes())).width(Length::Fill).height(Length::Fill).into()
}

/// 아이콘 파일 → svg/png, 없으면 앱 이름 첫 글자
fn icon<'a>(app: &App, path: Option<&PathBuf>) -> Element<'a, Message> {
    let size = dock::ICON;
    match path {
        Some(p) if p.extension().is_some_and(|e| e == "svg") => seon_ui::icon(&std::fs::read_to_string(p).unwrap_or_default(), size, size).into(),
        Some(p) => image(p.clone()).width(size).height(size).into(),
        None => container(text(app.name.chars().next().unwrap_or('?')).size(size * 0.42))
            .center(Length::Fixed(size))
            .style(|t| container::Style {
                background: Some(seon_ui::color(seon_ui::palette(t).secondary_container).into()),
                text_color: Some(seon_ui::color(seon_ui::palette(t).on_secondary_container)),
                border: border::rounded(radius::LG - 5.0),
                ..Default::default()
            })
            .into(),
    }
}

/// 같은 폴더의 seonOS 프로그램(seon-settings 등) 우선
fn launch(cmd: &str) {
    let mut parts = cmd.split_whitespace();
    let Some(bin) = parts.next() else { return };
    let local = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(bin))).filter(|p| p.exists());
    let bin = local.map_or(bin.into(), |p| p.into_os_string());
    if let Ok(mut child) = std::process::Command::new(bin).args(parts).spawn() {
        std::thread::spawn(move || child.wait()); // 좀비 방지
    }
}

fn find_icon(name: &str) -> Option<PathBuf> {
    ICON_THEMES.iter().find_map(|t| freedesktop_icons::lookup(name).with_theme(t).with_size(64).find())
}
