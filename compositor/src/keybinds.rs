//! 단축키 테이블. 새 단축키는 여기에만 추가하면 된다.

use smithay::input::keyboard::{Keysym, ModifiersState};

/// 기본 프로그램 (나중에 설정 파일로 빼면 됨)
pub const TERMINAL: &str = "foot";
/// Cmd+Space 런처. 지금은 외부 프로그램(fuzzel), 나중에 직접 만든 `seon-launcher` 로 교체
pub const LAUNCHER: &str = "fuzzel";

pub enum Action {
    Spawn(&'static str),
    CloseWindow,
    Minimize,
    Maximize,
    Restore,
    Quit,
}

/// Super(⌘/윈도우키) + 키 조합 → Action
pub fn lookup(mods: &ModifiersState, sym: Keysym) -> Option<Action> {
    if !mods.logo {
        return None;
    }
    match sym {
        Keysym::space => Some(Action::Spawn(LAUNCHER)),
        Keysym::Return => Some(Action::Spawn(TERMINAL)),
        Keysym::q => Some(Action::CloseWindow),
        Keysym::m => Some(Action::Minimize),
        Keysym::M => Some(Action::Restore), // Super+Shift+M
        Keysym::Up => Some(Action::Maximize),
        Keysym::Escape => Some(Action::Quit),
        _ => None,
    }
}
