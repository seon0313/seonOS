//! 앱 메뉴 (파일, 편집, 보기 ...). 앱이 내보낸 경우에만 표시 (menus/ 참고).
//! 누르면 그 메뉴 내용을 읽어 MenuOpened 로 보내고, 펼치기는 dropdown.rs 가 한다.

use iced::widget::row;
use iced::{Element, Task};
use seon_ipc::Focus;

use super::Module;
use crate::{dropdown::Owner, menus, ui::{self, Fx}, Message};

#[derive(Debug, Default)]
pub struct AppMenu {
    focus: Focus,
    items: Vec<menus::Top>,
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
            Message::MenuClicked(i, x) => {
                let (Some(addr), Some(top)) = (self.focus.menu.clone(), self.items.get(*i)) else { return Task::none() };
                let (i, x, key) = (*i, *x, top.key);
                return Task::perform(menus::open(addr.clone(), key), move |entries| Message::MenuOpened(i, x, addr.clone(), entries));
            }
            _ => {}
        }
        Task::none()
    }

    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        if self.items.is_empty() {
            return None;
        }
        let items = self.items.iter().enumerate().map(|(n, i)| {
            ui::pill(fx.text(n, &i.label)).selected(fx.open_menu == Some(Owner::App(n))).on_press_with(move |b| Message::MenuClicked(n, b.x)).into()
        });
        Some(row(items).into())
    }
}
