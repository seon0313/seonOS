//! 세션 하나를 맡는다. PAM 세션은 연 프로그램이 닫아야 하고, logind 는 부른 프로그램을 세션에 넣으므로 세션마다 따로 띄운다.
//!
//! 서비스가 부탁하는 것 (3번 소켓): user, password → 확인 / open → 세션을 열고 컴포지터 실행 / stop → 끝내기

use std::ffi::CString;
use std::io::Read;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use seon_login::{pam, people, wire, wire::Wire, Refused, Secret, LOOK, STATE};

use crate::vt;

/// 서비스와 말하는 소켓, 컴포지터에 물려줄 소켓
pub const CONTROL: RawFd = 3;
pub const LINK: RawFd = 4;

/// 로그인 화면을 돌리는 계정. 비밀번호가 없고 로그인할 수 없다
pub const GREETER: &str = "seon-greeter";

/// 설치 USB 로 켰을 때(iso/) 비밀번호 없이 바로 여는 계정. 그 ISO 에만 있는 서비스 설정이 정해 준다.
/// 설치한 시스템에는 이 설정도, PAM 파일도, 계정도 없다
pub fn live() -> Option<String> {
    std::env::var("SEON_LIVE_USER").ok().filter(|u| !u.is_empty())
}

/// 끝내라고 한 뒤 이만큼 지나도 안 끝나면 강제로
const PATIENCE: Duration = Duration::from_secs(3);

type Fail = Box<dyn std::error::Error>;

pub fn run() -> Result<(), Fail> {
    // Safety: 서비스가 이 번호들로 넘겨준다 (daemon.rs)
    let (control, link) = unsafe { (UnixStream::from(OwnedFd::from_raw_fd(CONTROL)), OwnedFd::from_raw_fd(LINK)) };
    for fd in [CONTROL, LINK] {
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    // 서비스가 죽으면 함께 끝난다
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) };
    let mut control = Wire::new(control);
    let (mut user, mut login) = (String::new(), None::<pam::Login>);
    loop {
        wait(&[control.fd()], None);
        let (lines, open) = control.receive();
        for line in lines {
            let (what, rest) = line.split_once('\t').unwrap_or((&line, ""));
            match what {
                "user" => user = rest.into(),
                "password" => {
                    let mut l = pam::Login::new(pam::SERVICE, &user, Secret::new(rest.into()));
                    let checked = l.as_mut().map_err(|r| *r).and_then(|l| l.check());
                    match checked {
                        Ok(()) => {
                            login = l.ok();
                            control.send(&["ok"]);
                        }
                        Err(r) => {
                            control.send(&["refused", r.id()]);
                            return Ok(());
                        }
                    }
                }
                "open" => {
                    let vt: i32 = rest.parse()?;
                    let greeter = user == GREETER;
                    let mut login = match login.take() {
                        Some(l) => l,
                        // 로그인 화면은 비밀번호 없이. 다른 계정은 확인을 거쳐야만 여기까지 온다
                        None if greeter => pam::Login::new(pam::GREETER, &user, Secret::default()).map_err(|r| r.id())?,
                        None if live().as_ref() == Some(&user) => pam::Login::new(pam::LIVE, &user, Secret::default()).map_err(|r| r.id())?,
                        None => return Err("비밀번호 확인 없이는 열지 않는다".into()),
                    };
                    let child = match open_session(&mut login, &user, vt, greeter) {
                        Ok(c) => c,
                        Err(e) => {
                            eprintln!("세션을 열지 못했다: {e}");
                            control.send(&["refused", Refused::Session.id()]);
                            return Ok(());
                        }
                    };
                    drop(link);
                    control.send(&["opened"]);
                    look_after(child, control);
                    return Ok(()); // login 이 버려지면서 PAM 세션이 닫힌다
                }
                "stop" => return Ok(()),
                _ => {}
            }
        }
        if !open {
            return Ok(());
        }
    }
}

/// 세션을 열고, 그 사람의 권한으로 컴포지터를 띄운다
fn open_session(login: &mut pam::Login, user: &str, vt: i32, greeter: bool) -> Result<Child, Fail> {
    let account = people::find(user).ok_or("계정이 없다")?;
    unsafe { libc::setsid() };
    let _tty = vt::control(vt)?;
    login.set_tty(&vt::path(vt));
    let env = [
        ("XDG_SESSION_TYPE", "wayland"),
        ("XDG_SESSION_CLASS", if greeter { "greeter" } else { "user" }),
        ("XDG_SESSION_DESKTOP", "seonos"),
        ("XDG_CURRENT_DESKTOP", "seonOS"),
        ("XDG_SEAT", "seat0"),
        ("XDG_VTNR", &vt.to_string()),
    ];
    for (k, v) in env {
        login.set_env(k, v);
    }
    // 보조 그룹은 세션을 열기 전에 (PAM 모듈이 더할 수도 있다)
    let name = CString::new(user)?;
    if unsafe { libc::initgroups(name.as_ptr(), account.gid) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    login.open().map_err(|r| r.id())?;
    share_gpu()?;

    let compositor = std::env::current_exe()?.with_file_name("seon-compositor");
    let mut command = if greeter {
        let mut c = Command::new(&compositor);
        c.arg("--greeter");
        c
    } else {
        // 로그인 셸처럼 프로필을 읽고 시작한다
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg("[ -f /etc/profile ] && . /etc/profile; [ -f \"$HOME/.profile\" ] && . \"$HOME/.profile\"; exec \"$0\" --session \"$@\"").arg(&compositor);
        if live().as_deref() == Some(user) {
            // 상단바와 독은 가리고 설치 앱부터. 무엇으로 설치하는지는 서비스 설정이 정해 준다 (SEONOS_INSTALLER)
            c.arg("--setup");
        }
        c
    };
    command.env_clear();
    for name in ["LANG", "LC_ALL", "RUST_LOG", "SEONOS_INSTALLER"] {
        if let Ok(v) = std::env::var(name) {
            command.env(name, v);
        }
    }
    let home = if greeter { format!("{STATE}/home").into() } else { account.home.clone() };
    command
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .env("HOME", &home)
        .env("USER", user)
        .env("LOGNAME", user)
        .env("SHELL", if account.shell.is_empty() { "/bin/sh" } else { &account.shell })
        .envs(login.env())
        .env(wire::ENV, LINK.to_string())
        .current_dir(if home.is_dir() { &home } else { std::path::Path::new("/") });
    if greeter {
        command.env("XDG_CONFIG_HOME", LOOK);
    }
    let (uid, gid) = (account.uid, account.gid);
    // Safety: fork 뒤에 시스템 콜만 부른다
    unsafe {
        command.pre_exec(move || {
            let ok = |r: libc::c_int| if r < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) };
            ok(libc::setgid(gid))?;
            ok(libc::setuid(uid))?;
            // 되돌아갈 수 있으면 안 된다
            if uid != 0 && libc::setuid(0) == 0 {
                return Err(std::io::Error::from_raw_os_error(libc::EPERM));
            }
            ok(libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM))?;
            ok(libc::fcntl(LINK, libc::F_SETFD, 0))
        });
    }
    Ok(command.spawn()?)
}

/// 그래픽 장치(렌더 노드)의 그룹도 더한다. 배포판에 따라 화면이 앞에 나와 있는 세션에만 권한을 주는데,
/// 우리는 뒤에서 준비하므로 그때 뜨는 상단바와 독이 느린 소프트웨어 그리기로 떨어진다
fn share_gpu() -> Result<(), Fail> {
    let nodes = std::fs::read_dir("/dev/dri").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("renderD"));
    let wanted = nodes.filter_map(|e| e.metadata().ok()).filter(|m| m.gid() != 0 && m.mode() & 0o060 == 0o060 && m.mode() & 0o006 != 0o006).map(|m| m.gid());
    let mut groups = [0; 256];
    // Safety: 넘긴 크기만큼만 쓴다
    let n = unsafe { libc::getgroups(groups.len() as libc::c_int, groups.as_mut_ptr()) };
    let mut groups: Vec<_> = groups[..n.max(0) as usize].to_vec();
    groups.extend(wanted);
    groups.sort_unstable();
    groups.dedup();
    if n < 0 || unsafe { libc::setgroups(groups.len(), groups.as_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

/// 컴포지터가 끝날 때까지. 서비스가 끝내라고 하면 끝낸다
fn look_after(mut child: Child, mut control: Wire) {
    let pid = child.id() as libc::pid_t;
    let Ok((mut ended, tell)) = UnixStream::pair() else { return };
    std::thread::spawn(move || {
        let _ = child.wait();
        drop(tell);
    });
    let mut deadline: Option<Instant> = None;
    use std::os::fd::AsRawFd;
    loop {
        // 끝내라고 한 뒤로는 서비스의 말을 더 듣지 않는다
        let fds = [ended.as_raw_fd(), control.fd()];
        let ready = wait(if deadline.is_some() { &fds[..1] } else { &fds }, deadline.map(|d| d.saturating_duration_since(Instant::now())));
        if ready & 1 != 0 {
            let _ = ended.read(&mut [0]);
            return;
        }
        if deadline.is_some() {
            unsafe { libc::kill(pid, libc::SIGKILL) };
            deadline = Some(Instant::now() + PATIENCE);
            continue;
        }
        let (lines, open) = control.receive();
        if !open || lines.iter().any(|l| l == "stop") {
            unsafe { libc::kill(pid, libc::SIGTERM) };
            deadline = Some(Instant::now() + PATIENCE);
        }
    }
}

/// 어느 하나에 소식이 올 때까지 (또는 시간이 다 될 때까지) 기다린다. 소식이 온 것의 비트
pub fn wait(fds: &[RawFd], limit: Option<Duration>) -> u32 {
    let mut polls: Vec<_> = fds.iter().map(|&fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect();
    let ms = limit.map_or(-1, |d| d.as_millis().min(i32::MAX as u128 - 1) as i32 + 1);
    let n = unsafe { libc::poll(polls.as_mut_ptr(), polls.len() as libc::nfds_t, ms) };
    if n <= 0 {
        return 0;
    }
    polls.iter().enumerate().filter(|(_, p)| p.revents != 0).map(|(i, _)| 1 << i).sum()
}
