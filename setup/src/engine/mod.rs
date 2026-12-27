//! 실행부: 화면이 시키는 일을 실제로 하는 쪽. 화면(app.rs, pages/)은 여기 있는 말만 알고, 누가 하는지는 모른다.
//!
//! | 실행부 | 언제 | 하는 일 |
//! |---|---|---|
//! | `fake.rs` | 기본. `seon-compositor --setup` 으로 시험할 때는 늘 이것 | **아무것도 하지 않는다.** 디스크와 네트워크는 지어낸 것이고, 진행률은 시계로 센다 |
//! | `external.rs` | 설치 디스크에서 `SEONOS_INSTALLER` 가 있을 때 | 그 프로그램에 줄로 시키고 줄로 듣는다 |
//!
//! 화면 → 실행부는 `Order`, 실행부 → 화면은 `News`. 어느 쪽도 기다리지 않는다.

mod external;
mod fake;

use iced::futures::channel::mpsc::UnboundedSender;
use seon_config::{ButtonSide, Mode, Wallpaper};
use seon_login::Secret;

/// 진짜 실행부의 명령. 설치 디스크의 세션이 정해 준다
pub const COMMAND: &str = "SEONOS_INSTALLER";

pub const GB: u64 = 1_000_000_000;
/// 빈 공간에 설치하려면 적어도 이만큼
pub const ROOM: u64 = 20 * GB;
/// 디스크를 지우고 설치할 때 맨 앞에 두는 시작 영역
pub const BOOT: u64 = 2 * GB;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 시작 영역, 복구 영역
    System,
    Windows,
    /// 사람이 쓰던 것
    Data,
    Free,
    SeonOs,
}

/// 디스크를 나눈 칸 하나
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub bytes: u64,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    /// 실행부가 알아보는 이름 (`/dev/nvme0n1` 등). 화면에는 안 보인다
    pub id: String,
    /// "내장 디스크 1"
    pub name: String,
    /// "NVMe"
    pub bus: String,
    pub bytes: u64,
    pub parts: Vec<Part>,
    /// 설치할 수 있나 (지금 켠 USB 는 못 한다)
    pub usable: bool,
}

/// 디스크를 어떻게 쓰나
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// 있던 것은 두고 빈 공간에
    Free,
    /// 모두 지우고
    Erase,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub name: String,
    /// 0~3
    pub level: u8,
    pub locked: bool,
}

/// 설치에 필요한 모든 것
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub disk: String,
    pub way: Way,
    /// 로그인 화면에 보이는 이름
    pub name: String,
    pub user: String,
    pub password: Secret,
    pub host: String,
    pub timezone: String,
    pub mode: Mode,
    pub wallpaper: Wallpaper,
    pub scale: f64,
    pub buttons: ButtonSide,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Networks,
    /// 비밀번호가 없는 네트워크면 빈 것
    Join(String, Secret),
    Disks,
    Install(Box<Plan>),
    /// 화면이 까맣게 된 뒤에
    Restart,
    Off,
}

/// 설치하는 동안 지금 하는 일
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Disk,
    Files,
    Boot,
    Settings,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Networks(Vec<Network>),
    Joined(String),
    /// 비밀번호가 틀렸거나 연결되지 않는다
    NotJoined,
    Disks(Vec<Disk>),
    Progress { percent: f32, phase: Phase },
    /// 실패했을 때 "로그 보기" 에 나올 줄. 화면은 마지막 몇 줄만 들고 있는다
    Log(String),
    Done,
    /// erased = 디스크에 있던 것이 이미 지워졌다
    Failed { erased: bool },
}

pub trait Engine {
    /// 바로 돌아온다. 결과는 `News` 로
    fn order(&mut self, order: Order);
}

pub fn start(news: UnboundedSender<News>) -> Box<dyn Engine> {
    match std::env::var(COMMAND).ok().filter(|_| !seon_ipc::rehearsing()) {
        Some(command) => Box::new(external::External::start(&command, news)),
        None => {
            eprintln!("가짜 설치: 디스크, 네트워크, 계정은 바뀌지 않는다");
            Box::new(fake::Fake::new(news))
        }
    }
}
