//! 앱 메뉴 펼침: 상단바 항목 바로 아래에 레이어 표면("seon-menu")으로 띄운다.
//! 모양은 seon-ui 메뉴, 뒤 블러·그림자·나타나는 애니메이션은 컴포지터가 그린다.
//! 항목을 누르거나, Esc, 바깥을 눌러 포커스를 잃으면 닫힌다.

use iced::{window, Element, Task};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings};
use seon_ipc::MenuAddress;
use seon_ui::menu;

use crate::menus::{Action, Entry};
use crate::Message;

/// 상단바와 메뉴 사이 간격
const GAP: i32 = 4;

pub struct Dropdown {
    pub id: window::Id,
    /// 몇 번째 최상위 항목의 메뉴인지
    pub index: usize,
    addr: MenuAddress,
    entries: Vec<Entry>,
}

impl Dropdown {
    /// x = 누른 항목의 왼쪽 (메뉴 글자가 항목 글자와 줄이 맞게 조금 왼쪽으로)
    pub fn open(index: usize, x: f32, addr: MenuAddress, entries: Vec<Entry>) -> (Self, Task<Message>) {
        let dropdown = Self { id: window::Id::unique(), index, addr, entries };
        let height = menu::height(&dropdown.items());
        let settings = NewLayerShellSettings {
            size: Some((menu::WIDTH as u32, height as u32)),
            layer: Layer::Overlay,
            anchor: Anchor::Top | Anchor::Left,
            margin: Some((GAP, 0, 0, (x - 6.0).max(4.0) as i32)),
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            namespace: Some("seon-menu".into()),
            ..Default::default()
        };
        let task = Task::done(Message::NewLayerShell { settings, id: dropdown.id });
        (dropdown, task)
    }

    pub fn close(&self) -> Task<Message> {
        Task::done(Message::RemoveWindow(self.id))
    }

    /// 항목 실행 (앱에 D-Bus 로 알림)
    pub fn activate(&self, action: Action) -> Task<Message> {
        Task::future(crate::menus::activate(self.addr.clone(), action)).discard()
    }

    fn items(&self) -> Vec<menu::Entry<'_, Message>> {
        self.entries
            .iter()
            .map(|e| match e {
                Entry::Item(label, keys, action) => menu::Entry::Item(label, keys, action.clone().map(Message::MenuActivate)),
                Entry::Separator => menu::Entry::Separator,
            })
            .collect()
    }

    pub fn view(&self) -> Element<'_, Message> {
        seon_ui::menu_surface(self.items())
    }
}
