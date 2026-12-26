use iced::Element;

use super::Module;
use crate::{system::System, ui::{self, Fx}, Message};
use seon_icons as icons;

/// 막대 0~3. 꺼져 있거나 연결이 없거나 장치가 없으면 흐리게
#[derive(Debug, Default)]
pub struct Wifi {
    level: Option<u8>,
}

impl Module for Wifi {
    fn system(&mut self, system: &System) {
        self.level = system.wifi.as_ref().filter(|w| w.on).and_then(|w| w.connected()).map(|n| n.level);
    }

    fn fades(&self) -> bool {
        false
    }

    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        Some(ui::pad(fx.icon(0, icons::wifi(self.level), 18.0, 14.4)).into())
    }
}
