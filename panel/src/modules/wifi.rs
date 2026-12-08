use iced::widget::text;
use iced::Element;

use super::Module;
use crate::Message;

/// /proc/net/wireless 에서 신호 세기(0~70)를 읽는다
#[derive(Default)]
pub struct Wifi {
    quality: Option<u32>,
}

impl Module for Wifi {
    fn tick(&mut self) {
        let data = std::fs::read_to_string("/proc/net/wireless").unwrap_or_default();
        self.quality = data
            .lines()
            .nth(2)
            .and_then(|l| l.split_whitespace().nth(2))
            .and_then(|q| q.trim_end_matches('.').parse().ok());
    }

    fn view(&self) -> Option<Element<'_, Message>> {
        let label = match self.quality {
            Some(q) => format!("Wi-Fi {}%", q * 100 / 70),
            None => "Wi-Fi 끔".into(),
        };
        Some(text(label).size(13).into())
    }
}
