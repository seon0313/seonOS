use chrono::{Datelike, Local, Timelike};
use iced::{Element, Task};

use super::Module;
use crate::{ui::{self, Fx}, Message};

/// 예: 12월 8일 (화) 오후 3:05
#[derive(Debug)]
pub struct Clock {
    text: String,
}

/// 지금 시각 (분까지)
pub fn minute_now() -> String {
    let now = Local::now();
    let day = ["일", "월", "화", "수", "목", "금", "토"][now.weekday().num_days_from_sunday() as usize];
    let (pm, hour) = now.hour12();
    let ampm = if pm { "오후" } else { "오전" };
    format!("{}월 {}일 ({day}) {ampm} {hour}:{:02}", now.month(), now.day(), now.minute())
}

impl Default for Clock {
    fn default() -> Self {
        Self { text: minute_now() }
    }
}

impl Module for Clock {
    fn update(&mut self, msg: &Message) -> Task<Message> {
        if let Message::Minute = msg {
            self.text = minute_now();
        }
        Task::none()
    }

    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        Some(ui::pad(fx.text(0, &self.text)).into())
    }
}
