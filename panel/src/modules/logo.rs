use iced::widget::svg;
use iced::Element;

use super::Module;
use crate::Message;

/// TODO: 클릭 시 시스템 메뉴 (이 컴퓨터에 관하여, 잠자기, 종료 ...)
pub struct Logo;

impl Module for Logo {
    fn view(&self) -> Option<Element<'_, Message>> {
        let handle = svg::Handle::from_memory(include_bytes!("../../assets/logo.svg"));
        Some(svg(handle).width(16).height(16).into())
    }
}
