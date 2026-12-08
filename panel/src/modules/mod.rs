//! 패널 모듈. 새 모듈 추가 = 파일 하나 만들고 아래 목록에 한 줄 추가.

mod app_menu;
mod app_name;
mod battery;
mod clock;
mod logo;
mod wifi;

use iced::{Element, Task};

use crate::Message;

pub trait Module {
    /// 1초마다 호출. 상태 표시 모듈(시계, 배터리 ...)용
    fn tick(&mut self) {}
    /// 모든 메시지(Focus, ...)가 모든 모듈에 전달된다. 필요한 것만 처리
    fn update(&mut self, _msg: &Message) -> Task<Message> {
        Task::none()
    }
    /// None 이면 표시 안 함
    fn view(&self) -> Option<Element<'_, Message>>;
}

/// 왼쪽, 왼→오 순서
pub fn left() -> Vec<Box<dyn Module>> {
    vec![Box::new(logo::Logo), Box::new(app_name::AppName::default()), Box::new(app_menu::AppMenu::default())]
}

/// 오른쪽, 왼→오 순서 (시계가 맨 오른쪽)
pub fn right() -> Vec<Box<dyn Module>> {
    vec![Box::new(wifi::Wifi::default()), Box::new(battery::Battery::default()), Box::new(clock::Clock)]
}
