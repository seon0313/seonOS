use iced::Element;

use super::Module;
use crate::{ui::{self, Fx}, Message};

/// TODO: 클릭 시 시스템 메뉴 (이 컴퓨터에 관하여, 잠자기, 종료 ...)
#[derive(Debug)]
pub struct Logo;

impl Module for Logo {
    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        let source = include_str!("../../assets/logo.svg").to_owned();
        Some(ui::pad(fx.icon(0, source, 16.0, 16.0)).into())
    }
}
