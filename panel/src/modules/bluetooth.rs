use iced::Element;

use super::Module;
use crate::{system::System, ui::{self, Fx}, Message};
use seon_icons as icons;

/// 켜짐 / 꺼짐(흐리게). 장치가 없으면 표시 안 함
#[derive(Debug, Default)]
pub struct Bluetooth {
    on: Option<bool>,
}

impl Module for Bluetooth {
    fn system(&mut self, system: &System) {
        self.on = system.bluetooth.as_ref().map(|b| b.on);
    }

    fn fades(&self) -> bool {
        false
    }

    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        let dim = if self.on? { 1.0 } else { 0.35 };
        Some(ui::pad(fx.dim_icon(0, icons::bluetooth(), 11.0, 14.4, dim)).padding([0, 5]).into())
    }
}
