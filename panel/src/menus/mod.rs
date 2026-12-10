//! 앱이 내보낸 메뉴 읽기와 실행. 방식마다 파일 하나:
//!   dbusmenu.rs - com.canonical.dbusmenu (KDE/Qt)
//!   gtk.rs      - org.gtk.Menus + org.gtk.Actions (GTK)
//!
//! 최상위(파일, 편집 ...)는 포커스가 바뀔 때 `top_level`, 펼친 내용은 열 때 `open`, 누르면 `activate`.

mod dbusmenu;
mod gtk;

use std::sync::Arc;

use seon_ipc::{MenuAddress, MenuKind};
use zbus::zvariant::OwnedValue;

/// 최상위 항목
#[derive(Debug, Clone)]
pub struct Top {
    pub label: String,
    pub key: Key,
}

/// 하위 메뉴를 찾는 열쇠
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Dbusmenu(i32),
    /// (group, menu)
    Gtk(u32, u32),
}

/// 펼친 메뉴의 한 줄
#[derive(Debug, Clone)]
pub enum Entry {
    /// 이름, 단축키, 누르면 할 일 (None = 비활성)
    Item(String, String, Option<Action>),
    Separator,
}

#[derive(Debug, Clone)]
pub enum Action {
    Dbusmenu(i32),
    /// "app.quit" 같은 동작 이름 + 인자
    Gtk(String, Option<Arc<OwnedValue>>),
}

async fn connect() -> Option<zbus::Connection> {
    zbus::Connection::session().await.ok()
}

/// 실패하면 빈 목록 (= 메뉴 표시 안 함)
pub async fn top_level(addr: MenuAddress) -> Vec<Top> {
    let Some(conn) = connect().await else { return vec![] };
    let items = match addr.kind {
        MenuKind::Dbusmenu => dbusmenu::top_level(&conn, &addr).await,
        MenuKind::Gtk => gtk::top_level(&conn, &addr).await,
    };
    items.unwrap_or_default()
}

/// 최상위 항목 하나를 펼친 내용
pub async fn open(addr: MenuAddress, key: Key) -> Vec<Entry> {
    let Some(conn) = connect().await else { return vec![] };
    let entries = match key {
        Key::Dbusmenu(id) => dbusmenu::open(&conn, &addr, id).await,
        Key::Gtk(group, menu) => gtk::open(&conn, &addr, (group, menu)).await,
    };
    entries.unwrap_or_default()
}

pub async fn activate(addr: MenuAddress, action: Action) {
    let Some(conn) = connect().await else { return };
    let result = match action {
        Action::Dbusmenu(id) => dbusmenu::activate(&conn, &addr, id).await,
        Action::Gtk(name, target) => gtk::activate(&conn, &addr, &name, target).await,
    };
    if let Err(e) = result {
        eprintln!("메뉴 실행 실패: {e}");
    }
}

/// "_File" → "File", "__" → "_" (단축키 표시용 밑줄 제거)
fn strip_mnemonic(s: &str) -> String {
    s.replace("__", "\0").replace('_', "").replace('\0', "_")
}

/// 수정키 + 키 → "Ctrl+Shift+S"
fn shortcut<'a>(mods: impl IntoIterator<Item = &'a str>, key: &str) -> String {
    let mut parts: Vec<String> = mods
        .into_iter()
        .map(|m| match m.to_ascii_lowercase().as_str() {
            "control" | "primary" | "ctrl" => "Ctrl".into(),
            "super" | "meta" => "Super".into(),
            other => {
                let mut c = other.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
            }
        })
        .collect();
    if key.is_empty() {
        return String::new();
    }
    parts.push(if key.chars().count() == 1 { key.to_uppercase() } else { key.to_string() });
    parts.join("+")
}

#[test]
fn shortcuts() {
    assert_eq!(shortcut(["Control", "Shift"], "s"), "Ctrl+Shift+S");
    assert_eq!(shortcut([], "F5"), "F5");
    assert_eq!(strip_mnemonic("_File"), "File");
}
