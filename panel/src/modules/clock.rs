use chrono::{Datelike, Local, Timelike};
use iced::widget::text;
use iced::Element;

use super::Module;
use crate::Message;

/// 예: 12월 8일 (화) 오후 3:05
pub struct Clock;

impl Module for Clock {
    fn view(&self) -> Option<Element<'_, Message>> {
        let now = Local::now();
        let day = ["일", "월", "화", "수", "목", "금", "토"][now.weekday().num_days_from_sunday() as usize];
        let (pm, hour) = now.hour12();
        let ampm = if pm { "오후" } else { "오전" };
        let s = format!("{}월 {}일 ({day}) {ampm} {hour}:{:02}", now.month(), now.day(), now.minute());
        Some(text(s).size(13).into())
    }
}
