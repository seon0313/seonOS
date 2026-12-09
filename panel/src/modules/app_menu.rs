//! 앱 메뉴 (파일, 편집, 보기 ...). 앱이 내보낸 경우에만 표시 (menus/ 참고).

use iced::widget::{button, row};
use iced::{Element, Task};
use seon_ipc::Focus;

use super::Module;
use crate::{menus, ui::Fx, Message};

#[derive(Debug, Default)]
pub struct AppMenu {
    focus: Focus,
    items: Vec<menus::Item>,
}

impl Module for AppMenu {
    fn update(&mut self, msg: &Message) -> Task<Message> {
        match msg {
            Message::Focus(f) => {
                self.focus = f.clone();
                self.items.clear();
                if let Some(addr) = f.menu.clone() {
                    let f = f.clone();
                    return Task::perform(menus::top_level(addr), move |items| Message::MenuLoaded(f.clone(), items));
                }
            }
            // 그 사이 포커스가 바뀌었으면 늦게 도착한 결과는 버림
            Message::MenuLoaded(f, items) if *f == self.focus => self.items = items.clone(),
            Message::MenuClicked(id) => println!("menu {id}"), // TODO: 드롭다운 (하위 메뉴 + Event "clicked")
            _ => {}
        }
        Task::none()
    }

    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        if self.items.is_empty() {
            return None;
        }
        let items = self.items.iter().enumerate().map(|(n, i)| {
            button(fx.text(n, &i.label)).padding([2, 6]).style(button::text).on_press(Message::MenuClicked(i.id)).into()
        });
        Some(row(items).spacing(2).into())
    }
}
