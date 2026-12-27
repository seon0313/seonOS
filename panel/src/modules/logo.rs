use iced::Element;

use super::Module;
use crate::{dropdown::Owner, ui::{self, Fx}, Message};

/// 누르면 시스템 메뉴 (logo_menu.rs)
#[derive(Debug)]
pub struct Logo;

impl Module for Logo {
    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        let source = include_str!("../../assets/logo.svg").to_owned();
        let open = fx.open_menu == Some(Owner::Logo);
        Some(ui::logo(fx.icon(0, source, 16.0, 16.0), open).on_press_with(|b| Message::LogoClicked(b.x)).into())
    }
}
