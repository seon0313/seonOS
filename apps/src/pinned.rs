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

/// 설치 앱을 시험하는 동안에만 독의 맨 끝에 있다 (컴포지터 `--setup`)
pub const SETUP: App = App {
    name: "seonOS 설치",
    icon: Icon { base: "#f1f2fa", edge: DARK_EDGE, art: r##"<path d="M43.5 36.0L37.7 39.3L33.5 42.4L26.6 48.4L20.4 55.1L17.3 59.1L15.0 62.4L12.1 67.7L7.7 78.5L3.5 90.4L3.2 92.1L3.3 93.3L3.9 94.9L4.6 95.9L5.4 96.7L6.9 97.6L8.6 98.1L9.8 98.1L10.9 97.8L12.5 97.1L13.8 95.9L18.7 89.7L23.5 84.1L37.0 70.6L41.8 66.8L44.2 65.3L46.8 64.0L50.1 62.8L50.9 68.5L51.2 74.8L51.1 82.6L50.7 88.9L49.3 99.8L43.1 134.4L40.5 152.0L39.5 160.0L38.4 171.9L37.9 181.7L37.7 193.7L38.3 207.5L39.2 215.4L40.0 221.2L41.5 228.9L42.8 234.6L44.0 238.4L46.0 243.8L48.3 249.0L50.1 252.6L53.1 257.5L57.6 263.2L61.6 267.0L66.2 270.3L68.9 271.8L73.9 273.8L80.7 275.0L83.7 275.0L89.0 274.4L95.5 272.4L100.3 270.1L104.8 267.4L109.1 264.5L115.3 259.6L122.0 253.4L127.6 247.6L133.6 240.9L138.5 234.5L143.8 227.1L151.0 215.7L152.0 225.2L154.1 234.6L155.9 240.2L159.9 249.0L162.9 253.9L166.4 258.4L170.2 262.6L175.8 267.2L180.5 270.1L187.0 272.9L193.8 274.3L199.2 274.6L206.0 273.8L212.3 271.8L217.1 269.6L225.1 264.8L232.3 259.2L239.0 253.0L244.6 247.3L250.7 240.6L258.2 231.2L263.6 223.9L268.0 217.3L274.9 206.2L278.8 199.3L284.3 188.6L288.3 180.5L296.3 162.2L300.6 151.0L306.4 135.1L312.5 116.0L315.7 104.5L318.7 91.8L320.3 84.0L321.7 75.1L334.6 70.3L335.4 69.8L336.3 68.7L336.8 67.9L337.1 66.6L336.9 64.7L336.3 63.5L335.4 62.4L333.8 61.6L331.9 61.4L323.0 62.8L323.3 54.2L323.0 49.2L322.4 44.2L321.3 39.2L318.9 33.4L316.3 29.1L314.8 27.3L310.0 23.0L305.6 20.2L299.4 17.8L296.8 17.3L291.4 16.7L286.0 17.0L283.1 17.6L278.0 19.3L276.6 20.0L272.0 23.0L269.5 25.0L266.7 27.9L264.6 30.4L261.1 36.8L259.0 43.7L258.2 50.8L258.7 56.3L259.3 59.3L260.4 63.1L261.5 65.8L265.3 71.5L267.2 73.4L271.2 76.7L277.0 79.8L283.1 81.5L288.1 82.1L294.1 82.0L300.3 81.3L297.3 95.0L293.1 110.0L289.5 121.5L280.2 146.9L273.9 161.6L270.9 168.5L265.9 178.8L258.3 192.5L252.5 202.1L248.0 208.6L243.8 214.2L238.9 220.5L231.5 228.5L226.3 233.5L223.4 235.8L218.0 239.9L215.3 241.8L209.8 244.4L207.5 245.2L205.4 245.6L203.5 245.7L202.1 245.6L199.5 244.6L198.4 243.8L195.5 240.5L194.2 238.6L191.8 233.9L189.7 228.1L189.1 225.7L188.0 219.6L187.3 209.6L187.5 199.5L188.6 187.5L190.1 177.5L191.4 169.6L195.1 150.0L197.6 138.2L199.2 128.6L200.2 120.7L200.6 116.7L201.1 107.4L201.2 102.1L200.6 99.3L199.5 96.7L198.8 95.5L197.0 93.3L194.8 91.5L192.3 90.2L189.6 89.3L186.8 89.1L184.0 89.3L181.3 90.2L178.8 91.5L177.6 92.3L175.6 94.3L174.1 96.7L173.5 98.0L167.4 112.5L164.3 121.6L161.8 131.0L158.4 146.7L157.0 153.9L151.3 167.7L145.1 181.8L140.0 192.2L134.3 202.3L130.5 208.6L123.8 217.9L121.7 220.7L116.8 226.3L109.2 233.9L103.7 238.5L101.0 240.3L95.6 243.5L93.2 244.5L90.6 245.3L88.3 245.8L87.0 245.9L86.2 245.7L85.2 244.6L82.8 240.7L79.6 231.8L77.9 225.3L77.1 221.9L76.0 215.1L75.1 207.8L74.7 203.9L74.3 193.7L74.5 181.8L74.8 175.5L75.9 163.6L76.9 155.9L79.1 141.6L85.4 106.2L87.1 92.5L87.7 82.7L87.6 78.8L87.4 73.0L86.0 63.3L84.5 57.8L82.6 52.5L79.1 46.1L74.6 40.5L72.2 38.5L67.6 35.5L64.8 34.3L59.5 33.1L56.6 32.8L55.1 32.9L48.5 34.0ZM292.0 60.1L290.6 58.9L289.8 58.1L289.7 57.6L290.0 55.0L291.9 50.2L293.2 47.7L294.5 45.8L295.6 45.2L296.4 45.0L298.2 45.3L299.8 46.5L300.7 47.8L301.5 49.8L302.2 52.3L302.6 55.2L302.7 58.2L302.7 63.5L299.3 62.9L296.4 62.1L293.9 61.1Z" fill="#4656a8" transform="translate(9.8 13.57) scale(0.13)"/>"## },
    run: &[],
    folder: None,
    ids: &[],
    separated: false,
};

/// 독이 쉬고 있을 때, 맨 끝에 있는 설치 앱 아이콘의 가운데가 독 한가운데에서 떨어진 거리
pub fn setup_center() -> f32 {
    use seon_theme::dock::{GAP, ICON, PADDING, SEPARATOR};
    let lines = APPS.iter().filter(|a| a.separated).count() as f32;
    let width = 2.0 * PADDING + (APPS.len() + 1) as f32 * (ICON + GAP) - GAP + lines * (GAP + SEPARATOR);
    width / 2.0 - PADDING - ICON / 2.0
}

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
