//! 앱 메뉴 펼침: 상단바 항목 바로 아래에 레이어 표면("seon-menu")으로 띄운다.
//! 모양은 seon-ui 메뉴, 뒤 블러·그림자·나타나는 애니메이션은 컴포지터가 그린다.
//! 항목을 누르거나, Esc, 바깥을 눌러 포커스를 잃으면 닫힌다.

use iced::{window, Element, Task};
use iced_layershell::reexport::{Anchor, NewLayerShellSettings};
use seon_ipc::MenuAddress;
use seon_ui::menu;

use crate::menus::{Action, Entry};
use crate::{popup::Popup, Message};

/// 상단바와 메뉴 사이 간격
const GAP: i32 = 4;

pub struct Dropdown {
    popup: Popup,
    /// 몇 번째 최상위 항목의 메뉴인지
    pub index: usize,
    addr: MenuAddress,
    entries: Vec<Entry>,
}

impl Dropdown {
    /// x = 누른 항목의 왼쪽 (메뉴 글자가 항목 글자와 줄이 맞게 조금 왼쪽으로)
    pub fn open(index: usize, x: f32, addr: MenuAddress, entries: Vec<Entry>) -> (Self, Task<Message>) {
        let height = menu::height(&items(&entries));
        let settings = NewLayerShellSettings {
            size: Some((menu::WIDTH as u32, height as u32)),
            anchor: Anchor::Top | Anchor::Left,
            margin: Some((GAP, 0, 0, (x - 6.0).max(4.0) as i32)),
            ..Default::default()
        };
        let (popup, task) = Popup::open("seon-menu", settings);
        (Self { popup, index, addr, entries }, task)
    }

    pub fn id(&self) -> window::Id {
        self.popup.id
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn is_gone(&self) -> bool {
        self.popup.is_gone()
    }

    pub fn close(&mut self) -> Task<Message> {
        self.popup.close()
    }

    pub fn remove(self) -> Task<Message> {
        self.popup.remove()
    }

    /// 항목 실행 (앱에 D-Bus 로 알림)
    pub fn activate(&self, action: Action) -> Task<Message> {
        Task::future(crate::menus::activate(self.addr.clone(), action)).discard()
    }

    pub fn view(&self) -> Element<'_, Message> {
        seon_ui::menu_surface(items(&self.entries))
    }
}

fn items(entries: &[Entry]) -> Vec<menu::Entry<'_, Message>> {
    let mut items = vec![];
    for entry in entries {
        items.push(match entry {
            Entry::Item(label, keys, action) => menu::Entry::Item(label, keys, action.clone().map(Message::MenuActivate)),
            Entry::Separator => menu::Entry::Separator,
        });
    }
    items
}
