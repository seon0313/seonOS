use iced::Element;
use seon_config::Settings;

use crate::ui::{segmented, setting_row};
use crate::Message;

const SCALES: &[f64] = &[1.0, 1.25, 1.5, 2.0];

pub fn view(s: &Settings) -> Vec<Element<'static, Message>> {
    let options = SCALES.iter().map(|&scale| (format!("{}%", (scale * 100.0) as u32), s.scale == scale, Message::Changed(Settings { scale, ..s.clone() })));
    vec![setting_row("화면 배율", "HiDPI 화면에서 글자와 UI 크기", segmented(options))]
}
