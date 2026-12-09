use iced::Element;

use super::Module;
use crate::{ui::{self, Fx}, Message};
use seon_icons as icons;

/// /proc/net/wireless 의 신호 세기(0~70) → 막대 0~3
#[derive(Debug, Default)]
pub struct Wifi {
    level: Option<u8>,
}

impl Module for Wifi {
    fn tick(&mut self) {
        let data = std::fs::read_to_string("/proc/net/wireless").unwrap_or_default();
        let quality: Option<u32> = data
            .lines()
            .nth(2)
            .and_then(|l| l.split_whitespace().nth(2))
            .and_then(|q| q.trim_end_matches('.').parse().ok());
        self.level = quality.map(|q| (q * 4 / 71).min(3) as u8);
    }

    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        Some(ui::pad(fx.icon(0, icons::wifi(self.level), 18.0, 14.4)).into())
    }
}
