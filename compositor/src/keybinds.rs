//! 단축키 테이블. 새 단축키는 여기에만 추가하면 된다.

use smithay::input::keyboard::{Keysym, ModifiersState};

/// 기본 프로그램 (나중에 설정 파일로 빼면 됨)
pub const TERMINAL: &str = "foot";

pub enum Action {
    Spawn(&'static str),
    /// 런처 열기/닫기 (독)
    Launcher,
    CloseWindow,
    Minimize,
    Maximize,
    Restore,
    /// 로그아웃할지 묻는다
    LogOut,
    /// 묻지 않고 바로 끝낸다. 셸이 멈춰도 빠져나올 수 있게 컴포지터가 혼자 한다
    Quit,
}

/// Super(⌘/윈도우키) + 키 조합 → Action
pub fn lookup(mods: &ModifiersState, sym: Keysym) -> Option<Action> {
    if !mods.logo {
        return None;
    }
    match sym {
        Keysym::space => Some(Action::Launcher),
        Keysym::Return => Some(Action::Spawn(TERMINAL)),
        Keysym::q => Some(Action::CloseWindow),
        Keysym::m => Some(Action::Minimize),
        Keysym::M => Some(Action::Restore), // Super+Shift+M
        Keysym::Up => Some(Action::Maximize),
        Keysym::Escape if mods.shift => Some(Action::Quit),
        Keysym::Escape => Some(Action::LogOut),
        _ => None,
    }
}
