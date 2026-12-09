use chrono::{Datelike, Local, Timelike};
use iced::Element;

use super::Module;
use crate::{ui::{self, Fx}, Message};

/// 예: 12월 8일 (화) 오후 3:05
#[derive(Debug, Default)]
pub struct Clock {
    text: String,
}

impl Module for Clock {
    fn tick(&mut self) {
        let now = Local::now();
        let day = ["일", "월", "화", "수", "목", "금", "토"][now.weekday().num_days_from_sunday() as usize];
        let (pm, hour) = now.hour12();
        let ampm = if pm { "오후" } else { "오전" };
        self.text = format!("{}월 {}일 ({day}) {ampm} {hour}:{:02}", now.month(), now.day(), now.minute());
    }

    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        Some(ui::pad(fx.text(0, &self.text)).into())
    }
}
