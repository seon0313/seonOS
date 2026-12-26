//! 패널 모듈. 새 모듈 추가 = 파일 하나 만들고 아래 목록에 한 줄 추가.
//!
//! 페이드 애니메이션은 자동: 모듈 상태(Debug 출력)가 바뀌면 그 모듈이 다시 페이드인 된다.
//! 그리기는 `ui::Fx` 의 text/bold/icon 을 쓰면 효과가 적용된다.

mod app_menu;
mod app_name;
mod battery;
mod bluetooth;
mod clock;
mod logo;
mod wifi;

use iced::{Element, Task};

pub use clock::minute_now;

use crate::{system::System, ui::Fx, Message};

pub trait Module: std::fmt::Debug {
    /// 기기 상태 (배터리, Wi-Fi ...). 바뀔 때마다 불린다
    fn system(&mut self, _system: &System) {}
    /// 내용이 바뀌면 다시 페이드인 할까. 켜고 끄는 상태 아이콘은 깜빡여 보이므로 처음 한 번만
    fn fades(&self) -> bool {
        true
    }
    /// 모든 메시지(Focus, ...)가 모든 모듈에 전달된다. 필요한 것만 처리
    fn update(&mut self, _msg: &Message) -> Task<Message> {
        Task::none()
    }
    /// None 이면 표시 안 함. 항목이 여러 개면 fx 의 인덱스 0, 1, 2 ... 순서로 나타남
    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>>;
}

/// 왼쪽, 왼→오 순서
pub fn left() -> Vec<Box<dyn Module>> {
    vec![Box::new(logo::Logo), Box::new(app_name::AppName::default()), Box::new(app_menu::AppMenu::default())]
}

/// 오른쪽 상태 묶음 (한 알약 안), 왼→오 순서
pub fn status() -> Vec<Box<dyn Module>> {
    vec![Box::new(wifi::Wifi::default()), Box::new(bluetooth::Bluetooth::default()), Box::new(battery::Battery::default())]
}

/// 맨 오른쪽, 왼→오 순서
pub fn right() -> Vec<Box<dyn Module>> {
    vec![Box::new(clock::Clock::default())]
}
