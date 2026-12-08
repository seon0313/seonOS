//! 독에 고정된 앱. 추가 = 한 줄. icon 은 아이콘 테마 이름 (/usr/share/icons)

/// 아이콘을 찾을 테마 순서 (없으면 앱 이름 첫 글자로 표시)
pub const ICON_THEMES: &[&str] = &["Papirus", "breeze", "Adwaita", "Humanity", "hicolor"];

pub struct App {
    pub name: &'static str,
    pub icon: &'static str,
    pub cmd: &'static str,
}

pub const APPS: &[App] = &[
    App { name: "터미널", icon: "utilities-terminal", cmd: "foot" },
    App { name: "파일", icon: "system-file-manager", cmd: "nautilus" },
    App { name: "브라우저", icon: "firefox", cmd: "firefox" },
    App { name: "설정", icon: "preferences-system", cmd: "gnome-control-center" },
];
