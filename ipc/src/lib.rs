//! 컴포지터 ↔ 셸 UI 통신.
//! 유닉스 소켓에 한 줄 = 메시지 하나, 필드는 탭으로 구분.
//!
//! 컴포지터 → 셸 UI:
//!   focus <TAB> app_id <TAB> title <TAB> menu_kind <TAB> menu_service <TAB> menu_path
//! 셸 UI → 컴포지터:
//!   shows-menu   (앱 메뉴를 대신 띄우는 클라이언트. 연결된 동안 앱은 자기 메뉴바를 숨긴다)

use std::path::PathBuf;

/// 패널이 접속하자마자 보내는 줄
pub const SHOWS_MENU: &str = "shows-menu\n";

/// $XDG_RUNTIME_DIR/seonos-<WAYLAND_DISPLAY>.sock
pub fn socket_path() -> PathBuf {
    socket_path_for(&std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into()))
}

pub fn socket_path_for(wayland_display: &str) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
    PathBuf::from(dir).join(format!("seonos-{wayland_display}.sock"))
}

/// 포커스된 창. 창이 없으면 Default (빈 값)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub app_id: String,
    pub title: String,
    /// 앱이 메뉴를 내보낸 경우 D-Bus 주소
    pub menu: Option<MenuAddress>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuAddress {
    pub kind: MenuKind,
    pub service: String,
    pub path: String,
}

/// 앱 메뉴를 내보내는 방식
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuKind {
    /// com.canonical.dbusmenu (KDE/Qt). 주소는 KDE appmenu 프로토콜로 받음
    Dbusmenu,
    /// org.gtk.Menus (GTK3/4). 주소는 gtk_shell1 프로토콜로 받음
    Gtk,
}

impl Focus {
    pub fn to_line(&self) -> String {
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let (kind, service, path) = match &self.menu {
            Some(m) => (if m.kind == MenuKind::Gtk { "gtk" } else { "dbusmenu" }, m.service.as_str(), m.path.as_str()),
            None => ("", "", ""),
        };
        format!("focus\t{}\t{}\t{kind}\t{}\t{}\n", clean(&self.app_id), clean(&self.title), clean(service), clean(path))
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let mut f = line.trim_end_matches('\n').split('\t');
        if f.next()? != "focus" {
            return None;
        }
        let (app_id, title, kind, service, path) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
        let kind = if kind == "gtk" { MenuKind::Gtk } else { MenuKind::Dbusmenu };
        let menu = (!service.is_empty()).then(|| MenuAddress { kind, service: service.into(), path: path.into() });
        Some(Focus { app_id: app_id.into(), title: title.into(), menu })
    }
}

#[test]
fn roundtrip() {
    let f = Focus {
        app_id: "org.kde.kate".into(),
        title: "a\tb".into(),
        menu: Some(MenuAddress { kind: MenuKind::Gtk, service: ":1.42".into(), path: "/org/app/menus/menubar".into() }),
    };
    let back = Focus::from_line(&f.to_line()).unwrap();
    assert_eq!(back.title, "a b");
    assert_eq!(back.menu, f.menu);
    assert_eq!(Focus::from_line(&Focus::default().to_line()), Some(Focus::default()));
}
