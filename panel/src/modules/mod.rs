//! 패널 모듈. 새 모듈 추가 = 파일 하나 만들고 아래 목록에 한 줄 추가.

mod battery;
mod clock;
mod menu;
mod wifi;

use iced::Element;

use crate::Message;

pub trait Module {
    /// 1초마다 호출. 상태 갱신이 필요한 모듈만 구현
    fn tick(&mut self) {}
    /// None 이면 표시 안 함 (예: 배터리 없는 데스크탑)
    fn view(&self) -> Option<Element<'_, Message>>;
}

/// 왼쪽, 왼→오 순서
pub fn left() -> Vec<Box<dyn Module>> {
    vec![Box::new(menu::Menu)]
}

/// 오른쪽, 왼→오 순서 (시계가 맨 오른쪽)
pub fn right() -> Vec<Box<dyn Module>> {
    vec![Box::new(wifi::Wifi::default()), Box::new(battery::Battery::default()), Box::new(clock::Clock)]
}
