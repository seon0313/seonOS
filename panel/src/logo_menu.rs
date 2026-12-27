//! 로고를 누르면 열리는 시스템 메뉴. 항목 추가 = `items` 에 한 줄.

use crate::ask::Question;
use crate::dropdown::Entry;
use crate::system::session::End;
use crate::Message;

/// 고르면 하는 일
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    About,
    Settings,
    Sleep,
    /// 확인 창을 거친다
    Ask(Question),
}

pub fn items() -> Vec<Entry> {
    let item = |label: &str, keys: &str, choice| Entry::Item(label.into(), keys.into(), Some(Message::Choice(choice).into()));
    vec![
        item("이 컴퓨터에 관하여", "", Choice::About),
        Entry::Separator,
        item("시스템 설정...", "", Choice::Settings),
        Entry::Separator,
        item("잠자기", "", Choice::Sleep),
        item("재시동...", "", Choice::Ask(Question::End(End::Restart))),
        item("시스템 종료...", "", Choice::Ask(Question::End(End::Off))),
        Entry::Separator,
        item("로그아웃...", "Super+Esc", Choice::Ask(Question::LogOut)),
    ]
}
