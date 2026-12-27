//! 독에 고정된 앱. 추가 = `APPS` 에 하나.
//!
//! 아이콘은 64×64 SVG 조각: 바탕색 하나 + 그 위 그림 + 얇은 테두리. 바깥 모양(둥근 네모)은 모두 같아서 여기 쓰지 않는다.

pub struct App {
    pub name: &'static str,
    pub icon: Icon,
    /// 설치돼 있는 첫 번째 것을 실행
    pub run: &'static [&'static str],
    /// 하나도 없으면 여는 폴더 (xdg-user-dir 이름)
    pub folder: Option<&'static str>,
    /// 이 앱 창의 app_id (실행 중 점 표시)
    pub ids: &'static [&'static str],
    /// 앞에 구분선
    pub separated: bool,
}

pub struct Icon {
    pub base: &'static str,
    pub edge: &'static str,
    pub art: &'static str,
}

/// 테두리: 밝은 바탕 / 어두운 바탕
pub const DARK_EDGE: &str = "rgba(0,0,0,0.12)";
pub const LIGHT_EDGE: &str = "rgba(255,255,255,0.14)";

/// 누르면 독이 위로 자라며 런처가 열린다 (dock/src/launcher/)
pub const LAUNCHER: usize = 0;
pub const SETTINGS: usize = APPS.len() - 1;

pub const APPS: &[App] = &[
    App {
        name: "런처",
        icon: Icon {
            base: "#4656a8",
            edge: DARK_EDGE,
            art: r##"<g transform="translate(11 11) scale(0.042)"><path d="M420 172L212 172A44 44 0 0 0 168 216L168 362A44 44 0 0 0 212 406L358.08 406A42 42 0 0 0 394.23 385.37L533.46 149.88A126 126 0 0 1 641.92 88L788 88A128 128 0 0 1 916 216L916 362A128 128 0 0 1 788 490L580 490A42 42 0 0 1 580 406L788 406A44 44 0 0 0 832 362L832 216A44 44 0 0 0 788 172L641.92 172A42 42 0 0 0 605.77 192.63L466.54 428.12A126 126 0 0 1 358.08 490L212 490A128 128 0 0 1 84 362L84 216A128 128 0 0 1 212 88L420 88A42 42 0 0 1 420 172Z" fill="#ffffff"/><path d="M500 625.21L566.66 562.8A40 40 0 0 1 621.34 621.2L540 697.35L540 734A40 40 0 0 1 460 734L460 697.35L378.66 621.2A40 40 0 0 1 433.34 562.8Z" fill="#ffffff"/><path d="M168 598L168 780A44 44 0 0 0 212 824L788 824A44 44 0 0 0 832 780L832 598A42 42 0 0 1 916 598L916 780A128 128 0 0 1 788 908L212 908A128 128 0 0 1 84 780L84 598A42 42 0 0 1 168 598Z" fill="#ffffff"/></g>"##,
        },
        run: &[],
        folder: None,
        ids: &[],
        separated: false,
    },
    App {
        name: "터미널",
        icon: Icon {
            base: "#26272d",
            edge: LIGHT_EDGE,
            art: r##"<path d="M18 23l9 9-9 9" fill="none" stroke="#f4f4f6" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M33 42h13" fill="none" stroke="#9a9ca6" stroke-width="4.8" stroke-linecap="round"/>"##,
        },
        run: &["foot", "ptyxis", "kgx", "gnome-terminal", "konsole", "xterm"],
        folder: None,
        ids: &["foot", "footclient", "org.gnome.Ptyxis", "org.gnome.Console", "org.gnome.Terminal", "org.kde.konsole"],
        separated: false,
    },
    App {
        name: "파일",
        icon: Icon {
            base: "#3b74dc",
            edge: DARK_EDGE,
            art: r##"<path d="M13 22a4.5 4.5 0 0 1 4.5-4.5h9a4.5 4.5 0 0 1 3.2 1.3l2.6 2.7H46.5a4.5 4.5 0 0 1 4.5 4.5V42a4.5 4.5 0 0 1-4.5 4.5h-29A4.5 4.5 0 0 1 13 42z" fill="#b9d0f8"/><rect x="13" y="26.5" width="38" height="20.5" rx="4.5" fill="#ffffff"/>"##,
        },
        run: &["nautilus", "dolphin", "thunar", "nemo", "pcmanfm"],
        folder: None,
        ids: &["org.gnome.Nautilus", "org.kde.dolphin", "thunar", "Thunar", "nemo", "pcmanfm"],
        separated: false,
    },
    App {
        name: "브라우저",
        icon: Icon {
            base: "#f7f7f9",
            edge: DARK_EDGE,
            art: r##"<circle cx="32" cy="32" r="18" fill="#14827a"/><path d="M14 32h36M32 14c-10.5 9-10.5 27 0 36M32 14c10.5 9 10.5 27 0 36" fill="none" stroke="#f7f7f9" stroke-width="2.6"/>"##,
        },
        run: &["firefox", "chromium", "chromium-browser", "google-chrome", "epiphany"],
        folder: None,
        ids: &["firefox", "org.mozilla.firefox", "chromium", "chromium-browser", "google-chrome", "org.gnome.Epiphany"],
        separated: false,
    },
    App {
        name: "음악",
        icon: Icon {
            base: "#eca23a",
            edge: DARK_EDGE,
            art: r##"<circle cx="32" cy="32" r="19" fill="#2a2422"/><circle cx="32" cy="32" r="13.5" fill="none" stroke="#4a413d" stroke-width="1.6"/><circle cx="32" cy="32" r="7.5" fill="#f8ead0"/><circle cx="32" cy="32" r="2" fill="#2a2422"/>"##,
        },
        run: &["rhythmbox", "gnome-music", "elisa", "lollypop", "amberol", "strawberry"],
        folder: Some("MUSIC"),
        ids: &["rhythmbox", "org.gnome.Rhythmbox3", "org.gnome.Music", "org.kde.elisa", "org.gnome.Lollypop", "io.bassi.Amberol", "strawberry"],
        separated: false,
    },
    App {
        name: "사진",
        icon: Icon {
            base: "#bcdcf0",
            edge: DARK_EDGE,
            art: r##"<circle cx="44" cy="21" r="6" fill="#ffcf57"/><path d="M-2 47L18 27c2-2 5-2 7 0l41 39H-2z" fill="#62ab80"/><path d="M22 66l20-22c2-2.2 5-2.2 7 0l19 21z" fill="#2c7657"/>"##,
        },
        run: &["gnome-photos", "shotwell", "gthumb", "gwenview", "loupe"],
        folder: Some("PICTURES"),
        ids: &["org.gnome.Photos", "shotwell", "org.gnome.Shotwell", "org.gnome.gThumb", "org.kde.gwenview", "org.gnome.Loupe"],
        separated: false,
    },
    App {
        name: "설정",
        icon: Icon {
            base: "#dcdee4",
            edge: DARK_EDGE,
            art: r##"<path d="M15 23.5h34M15 40.5h34" fill="none" stroke="#a6a9b4" stroke-width="4.4" stroke-linecap="round"/><circle cx="40" cy="23.5" r="7" fill="#3a3d46"/><circle cx="24" cy="40.5" r="7" fill="#3a3d46"/>"##,
        },
        run: &["seon-settings"],
        folder: None,
        ids: &["seon-settings"],
        separated: true,
    },
];

impl App {
    pub fn is_running(&self, windows: &[String]) -> bool {
        windows.iter().any(|w| self.ids.contains(&w.as_str()))
    }

    pub fn launch(&self) {
        use seon_config::program;
        match (program::first(self.run), self.folder) {
            (Some(command), _) => program::spawn(command),
            (None, Some(folder)) => {
                let mut open = std::process::Command::new("sh");
                open.args(["-c", r#"xdg-open "$(xdg-user-dir "$0")""#, folder]);
                program::spawn(open);
            }
            (None, None) => eprintln!("{}: 설치된 프로그램이 없음 ({})", self.name, self.run.join(", ")),
        }
    }
}
