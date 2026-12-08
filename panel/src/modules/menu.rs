use iced::widget::{button, row, text};
use iced::{font, Element, Font};

use super::Module;
use crate::Message;

const ITEMS: &[&str] = &["파일", "편집", "보기", "이동", "창"];

pub struct Menu;

impl Module for Menu {
    fn view(&self) -> Option<Element<'_, Message>> {
        let bold = Font { weight: font::Weight::Bold, ..Font::DEFAULT };
        let item = |label: &'static str, font| {
            button(text(label).size(13).font(font)).padding([2, 6]).style(button::text).on_press(Message::Menu(label))
        };
        let items = ITEMS.iter().map(|&l| item(l, Font::DEFAULT).into());
        Some(row![item("seonOS", bold)].extend(items).spacing(2).into())
    }
}
