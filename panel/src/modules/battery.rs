use iced::widget::row;
use iced::{Alignment, Element};

use super::Module;
use crate::{ui::{self, Fx}, Message};
use seon_icons as icons;

const PATH: &str = "/sys/class/power_supply/BAT0";

#[derive(Debug, Default)]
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

    /// 배터리가 없으면(데스크탑) 표시 안 함
    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        let p = self.percent?;
        let icon = fx.icon(1, icons::battery(p, self.charging), 25.0, 15.7);
        Some(ui::pad(row![fx.text(0, format!("{p}%")), icon].spacing(5).align_y(Alignment::Center)).into())
    }
}
