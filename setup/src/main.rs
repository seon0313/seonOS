//! 설치 앱. USB 로 켰을 때 먼저 뜬다: Welcome 손글씨 → 창 → Try seonOS / seonOS 설치.
//!
//! **이 앱은 화면만 맡는다.** 디스크를 읽고 쓰거나 계정을 만드는 코드는 여기 없다. 그런 일은 실행부(`engine/`)에 시키고,
//! 정해 준 것이 없으면 아무것도 하지 않는 가짜 실행부가 답한다.
//!
//!   app.rs    - 상태와 할 일
//!   intro.rs  - 처음 움직임의 때
//!   ink.rs    - Welcome 손글씨
//!   stage.rs  - 창: 펼쳐지기, 독으로 들어가기, 묻는 창
//!   turn.rs   - 단계 넘기기
//!   wrap.rs   - 떠오르기, 나타나고 사라지기, 크기 바꾸기
//!   parts.rs, look.rs - 부품과 색
//!   pages/    - 단계마다 화면 하나

mod app;
mod engine;
mod ink;
mod intro;
mod look;
mod pages;
mod parts;
mod stage;
mod turn;
mod wrap;

pub use app::{Message, Setup};
use iced::Color;
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};

pub const LAYER: &str = "seon-setup";

fn main() -> Result<(), iced_layershell::Error> {
    let mut app = iced_layershell::application(Setup::new, || LAYER.into(), Setup::update, pages::view)
        .theme(|s: &Setup| seon_ui::theme(s.config.mode))
        .style(|s, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: s.config.palette().on_surface.into() })
        .subscription(Setup::subscription)
        .settings(Settings {
            layer_settings: LayerShellSettings {
                anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
                layer: Layer::Overlay,
                size: Some((0, 0)),
                exclusive_zone: -1,
                keyboard_interactivity: KeyboardInteractivity::OnDemand,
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
