//! 상단 패널: 왼쪽 = 메뉴, 오른쪽 = 상태 표시. 각 요소는 modules/ 의 모듈.

mod modules;

use std::time::Duration;

use iced::widget::{container, row, Row, Space};
use iced::{Alignment, Color, Element, Length, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use modules::Module;

pub const HEIGHT: u32 = 28;

#[to_layer_message]
#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    Menu(&'static str),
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
    .subscription(|_| iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick))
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
    match msg {
        Message::Tick => panel.left.iter_mut().chain(&mut panel.right).for_each(|m| m.tick()),
        Message::Menu(name) => println!("menu: {name}"), // TODO: 드롭다운
        _ => {}
    }
    Task::none()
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
