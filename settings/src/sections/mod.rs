//! 설정 섹션. 새 섹션 = 파일 하나 + ALL 에 한 줄.
//! 섹션은 현재 설정을 받아 화면(보통 ui::group 묶음들)을 돌려주고, 바뀌면 Message::Changed(새 설정)을 보낸다.

mod about;
mod appearance;
mod display;
mod windows;

use iced::Element;
use seon_config::Settings;

use crate::Message;

pub struct Section {
    /// 명령줄에서 부르는 이름
    pub id: &'static str,
    pub name: &'static str,
    /// 왼쪽 목록 아이콘 (SVG, 선 색은 앱이 칠함)
    pub icon: &'static str,
    pub view: fn(&Settings) -> Element<'static, Message>,
}

pub const ALL: &[Section] = &[
    Section { id: "appearance", name: "모양", icon: icon!(r#"<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 0 0 16z" fill="black"/>"#), view: appearance::view },
    Section { id: "windows", name: "창", icon: icon!(r#"<rect x="3.5" y="5" width="17" height="14" rx="3"/><path d="M3.5 9h17"/>"#), view: windows::view },
    Section { id: "display", name: "디스플레이", icon: icon!(r#"<rect x="3" y="4.5" width="18" height="12" rx="2.5"/><path d="M9 20h6M12 16.5V20"/>"#), view: display::view },
    Section { id: "about", name: "이 컴퓨터 정보", icon: icon!(r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 11.5v4.5"/><circle cx="12" cy="8" r="1.2" fill="black" stroke="none"/>"#), view: about::view },
];

/// 24x24 선 아이콘 (둥근 끝, 두께 2 — seon-icons 와 같은 규칙)
macro_rules! icon {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
    };
}
use icon;
