use iced::widget::row;
use iced::{Alignment, Element};

use super::Module;
use crate::{system::System, ui::{self, Fx}, Message};
use seon_icons as icons;

#[derive(Debug, Default)]
pub struct Battery {
    percent: Option<u8>,
    charging: bool,
}

impl Module for Battery {
    fn system(&mut self, system: &System) {
        self.percent = system.battery.as_ref().map(|b| b.percent);
        self.charging = system.battery.as_ref().is_some_and(|b| b.charging());
    }

    fn fades(&self) -> bool {
        false
    }

    /// 배터리가 없으면(데스크탑) 표시 안 함
    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        let p = self.percent?;
        let icon = fx.icon(1, icons::battery(p, self.charging), 25.0, 15.7);
        Some(ui::pad(row![fx.text(0, format!("{p}%")), icon].spacing(5).align_y(Alignment::Center)).into())
    }
}
