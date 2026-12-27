//! 이 컴퓨터에서 로그인할 수 있는 사람들 (사람의 계정만. 루트와 서비스 계정은 뺀다).

use std::ffi::CStr;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    /// 계정 이름
    pub user: String,
    /// 화면에 보일 이름
    pub name: String,
}

impl Person {
    /// 계정 <TAB> 보일 이름 <TAB> 계정 … 을 읽는다
    pub fn from_fields(fields: &str) -> Vec<Self> {
        let mut fields = fields.split('\t').map(str::to_owned);
        std::iter::from_fn(|| Some(Self { user: fields.next()?, name: fields.next()? })).collect()
    }
}

/// 계정의 나머지 (세션을 열 때)
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub person: Person,
    pub uid: u32,
    pub gid: u32,
    pub home: PathBuf,
    pub shell: String,
}

/// 사람의 계정 번호 (login.defs 의 기본값)
const PEOPLE: std::ops::Range<u32> = 1000..60000;

fn account(p: &libc::passwd) -> Account {
    // Safety: getpw* 가 돌려준 것은 다음 호출까지 살아 있고, 바로 복사한다
    let text = |s: *const libc::c_char| if s.is_null() { String::new() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned() };
    let user = text(p.pw_name);
    let full = text(p.pw_gecos).split(',').next().unwrap_or_default().trim().to_owned();
    let person = Person { name: if full.is_empty() { user.clone() } else { full }, user };
    Account { person, uid: p.pw_uid, gid: p.pw_gid, home: text(p.pw_dir).into(), shell: text(p.pw_shell) }
}

/// 이름으로 찾기
pub fn find(user: &str) -> Option<Account> {
    let user = std::ffi::CString::new(user).ok()?;
    let p = unsafe { libc::getpwnam(user.as_ptr()).as_ref()? };
    Some(account(p))
}

/// 지금 이 프로그램을 돌리는 사람
pub fn me() -> Option<Account> {
    Some(account(unsafe { libc::getpwuid(libc::getuid()).as_ref()? }))
}

fn can_log_in(a: &Account) -> bool {
    PEOPLE.contains(&a.uid) && !["nologin", "false"].iter().any(|s| a.shell.ends_with(s))
}

/// 로그인할 수 있는 사람들. `last` 가 있으면 맨 앞에
pub fn all(last: &str) -> Vec<Account> {
    let mut found: Vec<Account> = vec![];
    unsafe {
        libc::setpwent();
        while let Some(p) = libc::getpwent().as_ref() {
            found.push(account(p));
        }
        libc::endpwent();
    }
    found.retain(can_log_in);
    // 네트워크 계정은 목록에 없을 수 있다
    if !found.iter().any(|a| a.person.user == last) {
        found.extend(find(last).filter(can_log_in));
    }
    found.sort_by_key(|a| (a.person.user != last, a.uid));
    found.dedup();
    found
}
