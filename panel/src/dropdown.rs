//! 메뉴 펼침: 상단바 항목 바로 아래에 레이어 표면("seon-menu")으로 띄운다. 로고의 시스템 메뉴와 앱 메뉴가 함께 쓴다.
//! 모양은 seon-ui 메뉴, 뒤 블러·그림자·나타나는 애니메이션은 컴포지터가 그린다.
//! 항목을 고르거나, Esc, 바깥을 눌러 포커스를 잃으면 닫힌다. 위아래 화살표와 Enter 로도 고를 수 있다.

use iced::keyboard::key::Named;
use iced::{window, Element, Task};
use iced_layershell::reexport::{Anchor, NewLayerShellSettings};
use seon_ui::menu;

use crate::{popup::Popup, Message};

/// 상단바와 메뉴 사이 간격
const GAP: i32 = 4;

/// 어느 항목의 메뉴인지
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Logo,
    /// 몇 번째 앱 메뉴
    App(usize),
}

#[derive(Clone, Debug)]
pub enum Entry {
    /// 이름, 단축키, 고르면 보낼 메시지 (None = 누를 수 없음)
    Item(String, String, Option<Box<Message>>),
    Separator,
}

pub struct Dropdown {
    popup: Popup,
    pub owner: Owner,
    entries: Vec<Entry>,
    /// 마우스나 키보드로 고른 줄
    picked: Option<usize>,
}

impl Dropdown {
    /// left = 메뉴의 왼쪽
    pub fn open(owner: Owner, left: f32, entries: Vec<Entry>) -> (Self, Task<Message>) {
        let height = menu::height(&items(&entries));
        let settings = NewLayerShellSettings {
            size: Some((menu::WIDTH as u32, height as u32)),
            anchor: Anchor::Top | Anchor::Left,
            margin: Some((GAP, 0, 0, left.max(4.0) as i32)),
            ..Default::default()
        };
        let (popup, task) = Popup::open("seon-menu", settings);
        (Self { popup, owner, entries, picked: None }, task)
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

    /// 닫히는 중에 다시 누름
    pub fn reopen(&mut self) {
        self.picked = None;
        self.popup.reopen();
    }

    pub fn remove(self) -> Task<Message> {
        self.popup.remove()
    }

    /// 사라지는 동안은 고른 줄을 그대로 둔다
    pub fn pick(&mut self, line: Option<usize>) {
        if self.is_open() {
            self.picked = line;
        }
    }

    /// 고르고 닫는다
    pub fn choose(&mut self, line: usize) -> Task<Message> {
        match self.entries.get(line) {
            Some(Entry::Item(_, _, Some(message))) if self.is_open() => {
                let message = Message::clone(message);
                self.picked = Some(line);
                Task::batch([self.close(), Task::done(message)])
            }
            _ => Task::none(),
        }
    }

    pub fn key(&mut self, key: Named) -> Task<Message> {
        let lines = items(&self.entries);
        let next = match key {
            Named::ArrowDown => menu::step(&lines, self.picked, true),
            Named::ArrowUp => menu::step(&lines, self.picked, false),
            Named::Home => menu::step(&lines, None, true),
            Named::End => menu::step(&lines, None, false),
            Named::Enter | Named::Space => return self.picked.map_or(Task::none(), |line| self.choose(line)),
            Named::Tab => return self.close(),
            _ => return Task::none(),
        };
        self.pick(next);
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        seon_ui::menu_surface(items(&self.entries), self.picked, Message::MenuPick)
    }
}

fn items(entries: &[Entry]) -> Vec<menu::Entry<'_, Message>> {
    let mut lines = vec![];
    for (i, entry) in entries.iter().enumerate() {
        lines.push(match entry {
            Entry::Item(label, keys, message) => menu::Entry::Item(label, keys, message.is_some().then_some(Message::MenuChoose(i))),
            Entry::Separator => menu::Entry::Separator,
        });
    }
    lines
}
