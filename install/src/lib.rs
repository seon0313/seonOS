//! seonOS 를 디스크에 설치한다. 화면(설치 앱)과 실제 일 사이의 약속은 여기 있는 타입이 전부다.
//!
//! 화면(setup/)은 권한이 없다. 루트로 도는 `seon-install` 을 자식으로 띄워 부탁한다:
//!
//! ```text
//! seon-install serve    설치 앱과 줄로 주고받는다 (serve.rs). 설치 앱이 쓰는 것
//! seon-install disks    표준 출력에 디스크 목록 (Vec<Disk>, JSON 한 줄). 시험과 스크립트에서
//! seon-install run      표준 입력에 계획 (Plan, JSON 한 줄) → 표준 출력에 소식 (News, 한 줄에 하나)
//! ```
//!
//! 설치는 켜진 ISO 안에서만 된다. 다른 컴퓨터에서 실행하면 디스크를 건드리기 전에 거절한다 (live.rs).

pub mod disks;
pub mod live;
mod networks;
pub mod run;
pub mod serve;
mod sh;

use serde::{Deserialize, Serialize};

/// 설치할 수 있는 가장 작은 크기. 풀면 5GB 쯤이고, 업데이트와 파일을 둘 자리를 더했다
pub const NEEDED: u64 = 15_000_000_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Disk {
    /// /dev/nvme0n1
    pub path: String,
    /// 고른 뒤에 디스크가 바뀌지 않았는지 볼 값. 계획에 그대로 돌려준다
    pub id: String,
    /// 모델 이름
    pub name: String,
    /// NVMe, SATA, USB …
    pub bus: String,
    pub size: u64,
    pub removable: bool,
    /// 파티션 표: gpt, dos, 없으면 빈 글
    pub table: String,
    pub parts: Vec<Part>,
    /// 들어 있는 운영체제
    pub systems: Vec<String>,
    /// 있던 것을 두고 설치할 수 있는 빈 공간 (바이트). 그렇게 할 수 없으면 None
    pub free: Option<u64>,
    /// 여기에 설치할 수 없는 까닭
    pub refused: Option<Refused>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub path: String,
    pub start: u64,
    pub size: u64,
    pub label: String,
    /// ntfs, ext4 … 모르면 빈 글
    pub kind: String,
    /// 부팅 프로그램들이 있는 EFI 파티션
    pub efi: bool,
    /// 사람의 파일이 없는 자리 (복구, 예약)
    pub system: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refused {
    /// 지금 켠 USB
    InstallMedia,
    TooSmall,
    ReadOnly,
    /// 이 디스크의 무언가가 쓰이고 있다
    InUse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// 디스크를 모두 지우고
    Erase,
    /// 있던 것은 두고 빈 공간에
    Free,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Plan {
    pub disk: String,
    pub id: String,
    pub how: How,
    /// 로그인 화면에 보일 이름
    pub name: String,
    /// 계정 이름
    pub user: String,
    pub password: String,
    /// 컴퓨터 이름
    pub host: String,
    pub timezone: String,
    /// settings.conf 의 내용
    pub settings: String,
}

impl std::fmt::Debug for Plan {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Plan {{ {} {:?} user {} host {} }}", self.disk, self.how, self.user, self.host)
    }
}

impl Drop for Plan {
    fn drop(&mut self) {
        // Safety: 0 은 올바른 UTF-8
        wipe(unsafe { self.password.as_bytes_mut() });
    }
}

/// 컴파일러가 "안 쓰는 값"이라며 빼 버리지 않게 하나씩 지운다
pub fn wipe(bytes: &mut [u8]) {
    for b in bytes {
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

/// 하던 일. 화면에 보이는 단계와 같다
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// 디스크 준비 중
    Disk,
    /// 파일 복사 중
    Files,
    /// 시동 설정 중
    Boot,
    /// 사용자 설정 적용 중
    Settings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum News {
    Step(Step),
    /// 전체에서 얼마나 (0~1). 줄어들지 않는다
    Progress(f32),
    Log(String),
    Done(bool),
    Failed(Failed),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Failed {
    pub step: Step,
    pub why: String,
    /// 디스크에 있던 것이 이미 지워졌다 (지우고 설치할 때만)
    pub touched: bool,
}

impl Plan {
    /// 화면이 이미 본 것이라도 루트 쪽에서 다시 본다. 여기 값이 파일과 명령에 들어간다
    pub fn check(&self) -> Result<(), String> {
        let word = |s: &str, extra: &str, max: usize| {
            s.len() <= max && s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || extra.contains(c))
        };
        if !word(&self.user, "_-", 32) {
            return Err(format!("쓸 수 없는 계정 이름: {:?}", self.user));
        }
        if !word(&self.host, "-", 63) || self.host.ends_with('-') {
            return Err(format!("쓸 수 없는 컴퓨터 이름: {:?}", self.host));
        }
        if self.name.chars().any(|c| c.is_control() || c == ':' || c == ',') || self.name.len() > 200 {
            return Err("이름에 쓸 수 없는 글자가 있다".into());
        }
        if self.password.is_empty() || self.password.chars().any(char::is_control) {
            return Err("비밀번호가 비었거나 쓸 수 없는 글자가 있다".into());
        }
        // 시간대 폴더 밖의 파일을 가리킬 수 없게
        if self.timezone.is_empty() || !self.timezone.chars().all(|c| c.is_ascii_alphanumeric() || "_-+/".contains(c)) {
            return Err(format!("모르는 시간대: {:?}", self.timezone));
        }
        if self.settings.len() > 64 * 1024 {
            return Err("설정이 너무 길다".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan { disk: "/dev/vda".into(), id: "x".into(), how: How::Erase, name: "홍길동".into(), user: "seon".into(), password: "비밀 p:w".into(), host: "seon-pc".into(), timezone: "Asia/Seoul".into(), settings: String::new() }
    }

    #[test]
    fn plans() {
        let bad = |change: &dyn Fn(&mut Plan)| {
            let mut p = plan();
            change(&mut p);
            p.check().is_err()
        };
        assert_eq!(plan().check(), Ok(()));
        for user in ["", "Seon", "1seon", "a b", "a:b", "a/b", "-a"] {
            assert!(bad(&|p| p.user = user.into()), "{user}");
        }
        assert!(bad(&|p| p.host = "a.b".into()));
        assert!(bad(&|p| p.name = "a:b".into()));
        assert!(bad(&|p| p.password = "a\nroot:x".into()));
        assert!(bad(&|p| p.timezone = "../../etc/shadow".into()));
        assert!(!format!("{:?}", plan()).contains("p:w"));
    }

    #[test]
    fn words() {
        assert_eq!(serde_json::to_string(&News::Step(Step::Files)).unwrap(), r#"{"step":"files"}"#);
        assert_eq!(serde_json::to_string(&News::Done(true)).unwrap(), r#"{"done":true}"#);
        assert_eq!(serde_json::to_string(&Refused::InstallMedia).unwrap(), r#""install-media""#);
    }
}
