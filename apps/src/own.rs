//! 흔한 앱에 입히는 seonOS 아이콘. 그림 규칙은 독과 같다 (64칸, 단색 바탕 + 면으로 그린 그림).
//!
//! 같은 일을 하는 앱이 여럿이면 `ids` 의 앞에 있는 하나만 쓴다 (똑같은 아이콘이 둘 생기지 않게).
//! 나머지 앱은 자기 아이콘을 회색 판에 올린다 (icons.rs).

use crate::pinned::{Icon, DARK_EDGE, LIGHT_EDGE};

pub struct Own {
    /// 데스크톱 파일 이름 (.desktop 앞)
    pub ids: &'static [&'static str],
    pub icon: Icon,
}

#[rustfmt::skip]
pub const OWN: &[Own] = &[
    // 계산기
    Own {
        ids: &["org.gnome.Calculator", "org.kde.kcalc", "io.elementary.calculator", "galculator", "qalculate-gtk", "mate-calc"],
        icon: Icon { base: "#33363f", edge: LIGHT_EDGE, art: r##"<rect x="15" y="13" width="34" height="13" rx="4" fill="#c9e3d4"/><circle cx="19" cy="34.5" r="3.9" fill="#e8e9ee"/><circle cx="32" cy="34.5" r="3.9" fill="#e8e9ee"/><circle cx="45" cy="34.5" r="3.9" fill="#eca23a"/><circle cx="19" cy="46" r="3.9" fill="#e8e9ee"/><circle cx="32" cy="46" r="3.9" fill="#e8e9ee"/><circle cx="45" cy="46" r="3.9" fill="#eca23a"/>"## },
    },
    // 달력
    Own {
        ids: &["org.gnome.Calendar", "org.kde.merkuro.calendar", "org.kde.korganizer", "io.elementary.calendar"],
        icon: Icon { base: "#f7f7f9", edge: DARK_EDGE, art: r##"<circle cx="19.5" cy="19.5" r="3.3" fill="#a6a9b4"/><circle cx="32" cy="19.5" r="3.3" fill="#a6a9b4"/><circle cx="44.5" cy="19.5" r="3.3" fill="#a6a9b4"/><circle cx="19.5" cy="32" r="3.3" fill="#a6a9b4"/><circle cx="32" cy="32" r="3.3" fill="#a6a9b4"/><circle cx="19.5" cy="44.5" r="3.3" fill="#a6a9b4"/><circle cx="32" cy="44.5" r="3.3" fill="#a6a9b4"/><circle cx="44.5" cy="44.5" r="3.3" fill="#a6a9b4"/><rect x="38" y="25.5" width="13" height="13" rx="4.2" fill="#3b74dc"/>"## },
    },
    // 시계
    Own {
        ids: &["org.gnome.clocks", "org.kde.kclock"],
        icon: Icon { base: "#f7f7f9", edge: DARK_EDGE, art: r##"<circle cx="32" cy="32" r="18" fill="none" stroke="#2a2c34" stroke-width="4.6"/><path d="M32 22v10l7 4.5" fill="none" stroke="#2a2c34" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="32" cy="32" r="2.6" fill="#e0553f"/>"## },
    },
    // 메모
    Own {
        ids: &["org.gnome.Notes", "com.vixalien.sticky", "org.kde.knotes", "xpad", "com.toolstack.Folio"],
        icon: Icon { base: "#f2cf63", edge: DARK_EDGE, art: r##"<path d="M17 23h30M17 33h30M17 43h17" fill="none" stroke="#7c5f12" stroke-width="4.4" stroke-linecap="round" stroke-linejoin="round"/>"## },
    },
    // 텍스트 편집기
    Own {
        ids: &["org.gnome.TextEditor", "org.gnome.gedit", "org.kde.kwrite", "org.kde.kate", "org.xfce.mousepad", "xed", "pluma"],
        icon: Icon { base: "#eef0f4", edge: DARK_EDGE, art: r##"<path d="M15 22h17M15 32h12M15 42h20" fill="none" stroke="#9599a6" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M41 20.5c2.600 0 4 1 4 3v17c0 2-1.4 3-4 3M49 20.5c-2.6 0-4 1-4 3M49 43.5c-2.6 0-4-1-4-3" fill="none" stroke="#3b74dc" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>"## },
    },
    // 문서 보기
    Own {
        ids: &["org.gnome.Papers", "org.gnome.Evince", "org.kde.okular", "atril", "xreader"],
        icon: Icon { base: "#d8604f", edge: DARK_EDGE, art: r##"<path d="M18 15.5a4 4 0 0 1 4-4h13L46 22.5V48.500a4 4 0 0 1-4 4H22a4 4 0 0 1-4-4z" fill="#ffffff"/><path d="M35 11.5v7a4 4 0 0 0 4 4h7z" fill="#f3b9b0"/><path d="M25 32h14M25 40h9" fill="none" stroke="#d8604f" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>"## },
    },
    // 메일
    Own {
        ids: &["org.gnome.Geary", "org.gnome.Evolution", "org.kde.kmail2", "io.elementary.mail"],
        icon: Icon { base: "#2f9e77", edge: DARK_EDGE, art: r##"<rect x="12" y="19" width="40" height="27" rx="5" fill="#ffffff"/><path d="M16 24l16 11.5L48 24" fill="none" stroke="#2f9e77" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>"## },
    },
    // 연락처
    Own {
        ids: &["org.gnome.Contacts", "org.kde.kaddressbook"],
        icon: Icon { base: "#8d99b5", edge: DARK_EDGE, art: r##"<circle cx="32" cy="25" r="8.5" fill="#ffffff"/><path d="M15.500 49.5c0-8 7.2-12.5 16.5-12.5s16.500 4.5 16.5 12.5a2.500 2.5 0 0 1-2.5 2.5h-28a2.500 2.5 0 0 1-2.5-2.5z" fill="#ffffff"/>"## },
    },
    // 지도
    Own {
        ids: &["org.gnome.Maps", "org.kde.marble"],
        icon: Icon { base: "#d5e6c9", edge: DARK_EDGE, art: r##"<path d="M-2 40c14-4 18 6 30 3s16-15 38-12v36H-2z" fill="#9cc7e6"/><path d="M20-4v18c0 8 10 8 10 16v40" fill="none" stroke="#ffffff" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/><path d="M44 12a9.500 9.5 0 0 1 9.5 9.5c0 6.5-9.5 15.5-9.5 15.5s-9.5-9-9.5-15.5A9.500 9.5 0 0 1 44 12z" fill="#e0553f"/><circle cx="44" cy="21.5" r="3.4" fill="#ffffff"/>"## },
    },
    // 날씨
    Own {
        ids: &["org.gnome.Weather", "org.kde.kweather"],
        icon: Icon { base: "#2f7f9b", edge: DARK_EDGE, art: r##"<path d="M12 34a20 20 0 0 1 40 0c-2.2-3-7.8-3-10 0-2.2-3-7.8-3-10 0-2.2-3-7.8-3-10 0-2.2-3-7.8-3-10 0z" fill="#ffffff"/><path d="M32 32v14.500a4.200 4.2 0 0 1-8.4 0" fill="none" stroke="#ffd98a" stroke-width="3.8" stroke-linecap="round" stroke-linejoin="round"/>"## },
    },
    // 카메라
    Own {
        ids: &["org.gnome.Snapshot", "org.gnome.Cheese", "org.kde.kamoso", "io.elementary.camera"],
        icon: Icon { base: "#c9cdd8", edge: DARK_EDGE, art: r##"<path d="M24.500 19.5l2.200-3.6a3 3 0 0 1 2.6-1.5h5.400a3 3 0 0 1 2.6 1.5l2.200 3.6z" fill="#2d3138"/><rect x="11.5" y="19" width="41" height="28" rx="6.5" fill="#2d3138"/><circle cx="32" cy="33" r="9.6" fill="#eef0f4"/><circle cx="32" cy="33" r="6" fill="#3b74dc"/>"## },
    },
    // 영상
    Own {
        ids: &["org.gnome.Showtime", "org.gnome.Totem", "org.kde.dragonplayer", "org.kde.haruna", "io.github.celluloid_player.Celluloid", "mpv"],
        icon: Icon { base: "#43404f", edge: LIGHT_EDGE, art: r##"<rect x="12" y="18" width="40" height="28" rx="6" fill="#f2f1f5"/><path d="M27.500 26.2c0-1.2 1.3-1.9 2.3-1.3l8.400 5.3c1 0.6 1 2 0 2.6l-8.4 5.3c-1 0.6-2.3-0.1-2.3-1.3z" fill="#e0553f" transform="translate(0 0.5)"/>"## },
    },
    // 그림판
    Own {
        ids: &["com.github.maoschanz.drawing", "com.github.PintaProject.Pinta", "pinta", "org.kde.kolourpaint", "mypaint"],
        icon: Icon { base: "#f6ead8", edge: DARK_EDGE, art: r##"<path d="M15 45c5-9 9-1 13-6s-3-9 3-13" fill="none" stroke="#d9503c" stroke-width="5.6" stroke-linecap="round" stroke-linejoin="round"/><path d="M34.5 32L49 15" fill="none" stroke="#3a3d46" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/><path d="M35.8 28.2l4.6 4c-1.4 4.2-4.6 6-9.4 5.8 2-2.6 1.4-7.6 4.8-9.8z" fill="#eca23a"/>"## },
    },
    // 화면 캡처
    Own {
        ids: &["org.gnome.Screenshot", "org.kde.spectacle", "org.xfce.screenshooter", "mate-screenshot"],
        icon: Icon { base: "#7fb7a4", edge: DARK_EDGE, art: r##"<path d="M15 24v-5a4 4 0 0 1 4-4h5M40 15h5a4 4 0 0 1 4 4v5M49 40v5a4 4 0 0 1-4 4h-5M24 49h-5a4 4 0 0 1-4-4v-5" fill="none" stroke="#ffffff" stroke-width="4.6" stroke-linecap="round" stroke-linejoin="round"/><circle cx="32" cy="32" r="7.5" fill="#ffffff"/>"## },
    },
    // 압축 풀기
    Own {
        ids: &["org.gnome.FileRoller", "org.kde.ark", "engrampa", "xarchiver"],
        icon: Icon { base: "#8a7f6d", edge: DARK_EDGE, art: r##"<rect x="32.5" y="10.5" width="6" height="3.4" rx="1.2" fill="#f3ead9"/><rect x="25.5" y="15.9" width="6" height="3.4" rx="1.2" fill="#f3ead9"/><rect x="32.5" y="21.3" width="6" height="3.4" rx="1.2" fill="#f3ead9"/><rect x="25.5" y="26.7" width="6" height="3.4" rx="1.2" fill="#f3ead9"/><rect x="32.5" y="32.1" width="6" height="3.4" rx="1.2" fill="#f3ead9"/><rect x="25.5" y="38" width="13" height="16" rx="4" fill="#f3ead9"/><rect x="29.6" y="45.5" width="4.8" height="4.8" rx="1.6" fill="#8a7f6d"/>"## },
    },
    // 소프트웨어
    Own {
        ids: &["org.gnome.Software", "org.kde.discover", "io.elementary.appcenter"],
        icon: Icon { base: "#efe0c8", edge: DARK_EDGE, art: r##"<path d="M14 25.5L18.500 16h27L50 25.5z" fill="#d6a062"/><rect x="14" y="25" width="36" height="24" rx="3.5" fill="#b57b42"/><rect x="27.5" y="25" width="9" height="11" rx="1.6" fill="#f6e9d2"/>"## },
    },
    // 시스템 모니터
    Own {
        ids: &["org.gnome.SystemMonitor", "gnome-system-monitor", "org.kde.plasma-systemmonitor", "net.nokyan.Resources", "io.missioncenter.MissionCenter", "org.xfce.taskmanager", "mate-system-monitor"],
        icon: Icon { base: "#1f3a3d", edge: LIGHT_EDGE, art: r##"<rect x="13.5" y="34" width="7" height="14" rx="3.5" fill="#4fae8f"/><rect x="23.5" y="24" width="7" height="24" rx="3.5" fill="#74d3b0"/><rect x="33.5" y="30" width="7" height="18" rx="3.5" fill="#4fae8f"/><rect x="43.5" y="16" width="7" height="32" rx="3.5" fill="#a6ecd0"/>"## },
    },
    // 게임
    Own {
        ids: &["org.gnome.Games", "page.kramo.Cartridges", "net.lutris.Lutris"],
        icon: Icon { base: "#5a5f9e", edge: DARK_EDGE, art: r##"<rect x="11" y="21" width="42" height="24" rx="12" fill="#f1f1fa"/><path d="M23 28.5v9M18.5 33h9" fill="none" stroke="#5a5f9e" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/><circle cx="38.5" cy="36" r="3" fill="#eca23a"/><circle cx="44.5" cy="30" r="3" fill="#5a5f9e"/>"## },
    },
];
