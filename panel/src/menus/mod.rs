//! 앱이 내보낸 메뉴의 최상위 항목(파일, 편집, ...) 읽기. 방식마다 파일 하나.

mod dbusmenu;
mod gtk;

use seon_ipc::{MenuAddress, MenuKind};

#[derive(Debug, Clone)]
pub struct Item {
    pub id: i32,
    pub label: String,
}

/// 실패하면 빈 목록 (= 메뉴 표시 안 함)
pub async fn top_level(addr: MenuAddress) -> Vec<Item> {
    let Ok(conn) = zbus::Connection::session().await else { return vec![] };
    let items = match addr.kind {
        MenuKind::Dbusmenu => dbusmenu::load(&conn, &addr).await,
        MenuKind::Gtk => gtk::load(&conn, &addr).await,
    };
    items.unwrap_or_default()
}

/// "_File" → "File", "__" → "_" (단축키 표시용 밑줄 제거)
fn strip_mnemonic(s: &str) -> String {
    s.replace("__", "\0").replace('_', "").replace('\0', "_")
}
