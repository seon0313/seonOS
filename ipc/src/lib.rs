//! 컴포지터 → 셸 UI 이벤트.
//! 유닉스 소켓에 한 줄 = 이벤트 하나, 필드는 탭으로 구분.
//!
//!   focus <TAB> app_id <TAB> title <TAB> menu_service <TAB> menu_path

use std::path::PathBuf;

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
    /// 앱이 메뉴를 내보낸 경우 D-Bus 주소 (com.canonical.dbusmenu)
    pub menu: Option<MenuAddress>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuAddress {
    pub service: String,
    pub path: String,
}

impl Focus {
    pub fn to_line(&self) -> String {
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let (service, path) = self.menu.as_ref().map_or(("", ""), |m| (&m.service, &m.path));
        format!("focus\t{}\t{}\t{}\t{}\n", clean(&self.app_id), clean(&self.title), clean(service), clean(path))
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let mut f = line.trim_end_matches('\n').split('\t');
        if f.next()? != "focus" {
            return None;
        }
        let (app_id, title, service, path) = (f.next()?, f.next()?, f.next()?, f.next()?);
        let menu = (!service.is_empty()).then(|| MenuAddress { service: service.into(), path: path.into() });
        Some(Focus { app_id: app_id.into(), title: title.into(), menu })
    }
}

#[test]
fn roundtrip() {
    let f = Focus {
        app_id: "org.kde.kate".into(),
        title: "a\tb".into(),
        menu: Some(MenuAddress { service: ":1.42".into(), path: "/MenuBar/1".into() }),
    };
    let back = Focus::from_line(&f.to_line()).unwrap();
    assert_eq!(back.title, "a b");
    assert_eq!(back.menu, f.menu);
    assert_eq!(Focus::from_line(&Focus::default().to_line()), Some(Focus::default()));
}
