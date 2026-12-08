use iced::widget::text;
use iced::Element;

use super::Module;
use crate::Message;

const PATH: &str = "/sys/class/power_supply/BAT0";

#[derive(Default)]
pub struct Battery {
    percent: Option<u8>,
    charging: bool,
}

impl Module for Battery {
    fn tick(&mut self) {
        let read = |f| std::fs::read_to_string(format!("{PATH}/{f}")).unwrap_or_default();
        self.percent = read("capacity").trim().parse().ok();
        self.charging = read("status").trim() == "Charging";
    }

    fn view(&self) -> Option<Element<'_, Message>> {
        let p = self.percent?;
        Some(text(format!("{}{p}%", if self.charging { "⚡" } else { "" })).size(13).into())
    }
}
