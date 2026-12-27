//! 로그인: 비밀번호 확인(`pam`), 로그인할 수 있는 사람들(`people`), 컴포지터와 로그인 서비스 사이의 말(`wire`).
//!
//! 이 크레이트의 프로그램 `seon-login` 은 컴퓨터를 켰을 때 뜨는 서비스다 (main.rs, daemon.rs, worker.rs).
//! 창 모드(개발용)에서는 서비스 없이 컴포지터가 `pam` 만 쓴다.

pub mod pam;
pub mod people;
pub mod secret;
pub mod wire;

pub use people::Person;
pub use secret::Secret;

/// 서비스가 적어 두는 곳. 마지막에 로그인한 사람과 로그인 화면의 모습
pub const STATE: &str = "/var/lib/seon-login";
/// 로그인 화면이 읽는 설정의 `XDG_CONFIG_HOME`: 마지막으로 로그인한 사람의 배경, 색 모드, 배율
pub const LOOK: &str = "/var/lib/seon-login/look";

/// 로그인할 수 없는 까닭
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// 비밀번호가 다르다
    Wrong,
    /// 여러 번 틀려서 잠시 막혔다
    TooMany,
    /// 비밀번호나 계정의 기한이 지났다
    Expired,
    /// 이 계정은 로그인할 수 없다
    Denied,
    /// 확인할 방법이 없거나 고장
    Broken,
    /// 비밀번호는 맞지만 세션이 열리지 않았다
    Session,
}

impl Refused {
    const ALL: [(Self, &str); 6] =
        [(Self::Wrong, "wrong"), (Self::TooMany, "too-many"), (Self::Expired, "expired"), (Self::Denied, "denied"), (Self::Broken, "broken"), (Self::Session, "session")];

    pub fn id(self) -> &'static str {
        Self::ALL.iter().find(|a| a.0 == self).map_or("broken", |a| a.1)
    }

    /// 모르는 말이면 고장으로 친다
    pub fn from_id(id: &str) -> Self {
        Self::ALL.iter().find(|a| a.1 == id).map_or(Self::Broken, |a| a.0)
    }
}
