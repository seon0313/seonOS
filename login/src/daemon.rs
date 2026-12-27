//! 로그인 화면과 세션을 번갈아 띄우는 순서.
//!
//! ```text
//! 켜짐      로그인 화면을 띄운다 ── ready ──▶ 화면을 넘긴다
//! 로그인    check ▶ 확인 ▶ 세션을 뒤에서 연다 ── ready ──▶ leave ── left ──▶ 화면을 넘긴다 ── shown ──▶ 로그인 화면을 끝낸다
//! 로그아웃  may-log-out ▶ 로그인 화면을 뒤에서 미리 띄운다 (안 하기로 하면 끝낸다)
//!           log-out ▶ 아직이면 띄운다 ── ready, gone ──▶ 화면을 넘긴다 ── shown ──▶ 세션을 끝낸다
//! ```
//!
//! 설치 USB 로 켰을 때(worker::live)는 로그인 화면 없이 그 계정의 세션을 바로 열고, 끝나면 다시 연다.

use std::collections::VecDeque;
use std::fs;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{chown, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use seon_config::Settings;
use seon_login::{people, wire::Wire, Refused, LOOK, STATE};

use crate::{vt, worker};

/// 로그인 화면이 이 시간 안에 이만큼 죽으면 그만둔다 (systemd 가 글자 로그인으로 넘긴다)
const TRIES: usize = 4;
const WITHIN: Duration = Duration::from_secs(60);

type Fail = Box<dyn std::error::Error>;

/// 컴포지터 하나와 그것을 맡은 worker
struct Place {
    worker: Child,
    control: Wire,
    link: Wire,
    vt: i32,
    user: String,
    /// 그릴 준비가 됐다
    ready: bool,
    /// 화면에 나왔다
    shown: bool,
}

impl Place {
    fn new(user: &str) -> Result<Self, Fail> {
        let (control, theirs) = UnixStream::pair()?;
        let (link, given) = UnixStream::pair()?;
        let mut command = Command::new(std::env::current_exe()?);
        command.arg("--worker");
        let (a, b) = (theirs.as_raw_fd(), given.as_raw_fd());
        // Safety: fork 뒤에 dup 만 부른다. 3, 4번이 이미 a, b 일 수도 있어서 먼저 높은 번호로 옮긴다
        unsafe {
            command.pre_exec(move || {
                let up = |fd| libc::fcntl(fd, libc::F_DUPFD, 10);
                let (a, b) = (up(a), up(b));
                if a < 0 || b < 0 || libc::dup2(a, worker::CONTROL) < 0 || libc::dup2(b, worker::LINK) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                libc::close(a);
                libc::close(b);
                Ok(())
            });
        }
        let worker = command.spawn()?;
        let mut control = Wire::new(control);
        control.send(&["user", user]);
        Ok(Self { worker, control, link: Wire::new(link), vt: 0, user: user.into(), ready: false, shown: false })
    }

    /// 빈 화면을 하나 골라 세션을 연다
    fn open(&mut self) -> Result<(), Fail> {
        // worker 가 스스로 열 때까지 우리가 잡아 둘 수는 없지만, 세션은 한 번에 하나만 연다
        self.vt = vt::free()?.0;
        self.control.send(&["open", &self.vt.to_string()]);
        Ok(())
    }

    fn stop(mut self) {
        self.control.send(&["stop"]);
        // 끝날 때까지 기다리느라 화면이 멈추지 않게
        std::thread::spawn(move || {
            let _ = self.worker.wait();
        });
    }
}

#[derive(Default)]
struct Daemon {
    greeter: Option<Place>,
    session: Option<Place>,
    /// 비밀번호를 확인하는 중
    checking: Option<Place>,
    /// 로그아웃하는 중이고, 배경만 남았나
    leaving: Option<bool>,
    fallen: VecDeque<Instant>,
    live: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Who {
    Greeter,
    Session,
    Checking,
}

pub fn run() -> Result<(), Fail> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("루트로 실행해야 한다 (systemd 서비스)".into());
    }
    prepare()?;
    let stop = signals()?;
    let before = vt::current();
    let done = serve(stop);
    // 빈 화면에 두지 않고, 우리가 시작하기 전에 보던 곳으로
    if let Ok(vt) = before {
        vt::activate(vt);
    }
    done
}

fn serve(stop: UnixStream) -> Result<(), Fail> {
    let mut d = Daemon { live: worker::live(), ..Daemon::default() };
    d.start()?;
    loop {
        let mut from: Vec<(Who, bool, RawFd)> = vec![];
        for who in [Who::Greeter, Who::Session, Who::Checking] {
            if let Some(p) = d.place(who) {
                from.extend([(who, true, p.control.fd()), (who, false, p.link.fd())]);
            }
        }
        let mut fds: Vec<RawFd> = from.iter().map(|f| f.2).collect();
        fds.push(stop.as_raw_fd());
        let ready = worker::wait(&fds, None);
        if ready & (1 << from.len()) != 0 {
            for p in [d.greeter.take(), d.checking.take(), d.session.take()].into_iter().flatten() {
                let mut p = p;
                p.control.send(&["stop"]);
                let _ = p.worker.wait();
            }
            return Ok(());
        }
        for (i, (who, control, fd)) in from.into_iter().enumerate() {
            // 앞의 소식을 처리하는 사이에 바뀌었을 수 있다
            let same = |p: &Place| if control { p.control.fd() == fd } else { p.link.fd() == fd };
            if ready & (1 << i) == 0 || !d.place(who).as_ref().is_some_and(same) {
                continue;
            }
            let Some(p) = d.place(who) else { continue };
            let (lines, open) = if control { p.control.receive() } else { p.link.receive() };
            for line in lines {
                let (what, rest) = line.split_once('\t').unwrap_or((&line, ""));
                if control { d.worker_says(who, what, rest)? } else { d.compositor_says(who, what, rest)? }
            }
            if !open {
                if control {
                    d.ended(who)?;
                } else if let Some(p) = d.place(who) {
                    // 컴포지터가 끝났다. 곧 worker 도 끝난다. 그때까지 바쁘게 돌지 않게 끊긴 소켓을 치운다
                    if let Ok((quiet, other)) = UnixStream::pair() {
                        std::mem::forget(other);
                        p.link = Wire::new(quiet);
                    }
                }
            }
        }
    }
}

impl Daemon {
    fn place(&mut self, who: Who) -> &mut Option<Place> {
        match who {
            Who::Greeter => &mut self.greeter,
            Who::Session => &mut self.session,
            Who::Checking => &mut self.checking,
        }
    }

    fn start(&mut self) -> Result<(), Fail> {
        let Some(user) = &self.live else { return self.start_greeter() };
        let mut p = Place::new(user)?;
        p.open()?;
        self.session = Some(p);
        Ok(())
    }

    fn start_greeter(&mut self) -> Result<(), Fail> {
        if self.greeter.is_some() {
            return Ok(());
        }
        let mut p = Place::new(worker::GREETER)?;
        p.open()?;
        let mut who = vec!["who".to_string()];
        who.extend(people::all(&last()).into_iter().flat_map(|a| [a.person.user, a.person.name]).map(|s| s.replace('\t', " ")));
        p.link.send(&who.iter().map(String::as_str).collect::<Vec<_>>());
        self.greeter = Some(p);
        Ok(())
    }

    /// 로그인 화면으로 넘겨도 되면 넘긴다
    fn turn_to_greeter(&mut self) {
        // 세션이 있으면 배경만 남을 때까지 기다린다
        if self.session.is_some() && self.leaving != Some(true) {
            return;
        }
        if let Some(g) = self.greeter.as_ref().filter(|g| g.ready && !g.shown) {
            vt::activate(g.vt);
        }
    }

    fn turn_to_session(&self) {
        if let Some(s) = self.session.as_ref().filter(|s| s.ready && !s.shown) {
            vt::activate(s.vt);
        }
    }

    fn refuse(&mut self, why: Refused) {
        if let Some(g) = &mut self.greeter {
            g.link.send(&["refused", why.id()]);
        }
    }

    fn compositor_says(&mut self, who: Who, what: &str, rest: &str) -> Result<(), Fail> {
        match (who, what) {
            (_, "ready") => {
                if let Some(p) = self.place(who) {
                    p.ready = true;
                }
                match who {
                    Who::Greeter => self.turn_to_greeter(),
                    _ => {
                        match &mut self.greeter {
                            Some(g) => g.link.send(&["leave"]),
                            None => self.turn_to_session(),
                        }
                    }
                }
            }
            (_, "shown") => {
                if let Some(p) = self.place(who) {
                    p.shown = true;
                }
                // 넘겨받았으니 앞의 것을 끝낸다
                let old = match who {
                    Who::Greeter if self.leaving.take().is_some() => self.session.take(),
                    Who::Session => self.greeter.take(),
                    _ => None,
                };
                if let Some(old) = old {
                    old.stop();
                }
            }
            (Who::Greeter, "check") => {
                let Some((user, password)) = rest.split_once('\t') else { return Ok(()) };
                // 한 번에 하나만. 로그인 화면에 보여준 사람만
                if self.checking.is_some() || self.session.is_some() {
                    return Ok(());
                }
                if !people::all(&last()).iter().any(|a| a.person.user == user) {
                    self.refuse(Refused::Wrong);
                    return Ok(());
                }
                let mut p = Place::new(user)?;
                p.control.send(&["password", password]);
                self.checking = Some(p);
            }
            (Who::Greeter, "left") => self.turn_to_session(),
            (Who::Session, "look") => remember_look(rest),
            // 돌아갈 로그인 화면이 없다. 세션이 다 사라지면 새로 연다
            (Who::Session, "may-log-out" | "log-out") if self.live.is_some() => {}
            (Who::Session, "gone") if self.live.is_some() => {
                if let Some(p) = &mut self.session {
                    p.control.send(&["stop"]);
                }
            }
            (Who::Session, "may-log-out") if self.leaving.is_none() => {
                if rest == "1" {
                    self.start_greeter()?;
                } else if let Some(g) = self.greeter.take_if(|g| !g.shown) {
                    g.stop();
                }
            }
            (Who::Session, "log-out") => {
                self.leaving = Some(false);
                self.start_greeter()?;
            }
            (Who::Session, "gone") => {
                self.leaving = Some(true);
                self.turn_to_greeter();
            }
            _ => {}
        }
        Ok(())
    }

    fn worker_says(&mut self, who: Who, what: &str, rest: &str) -> Result<(), Fail> {
        match (who, what) {
            (Who::Checking, "ok") => {
                let mut p = self.checking.take().unwrap();
                let _ = fs::write(format!("{STATE}/last"), &p.user);
                match p.open() {
                    Ok(()) => self.session = Some(p),
                    Err(e) => {
                        eprintln!("세션을 열지 못했다: {e}");
                        p.stop();
                        self.refuse(Refused::Session);
                    }
                }
            }
            (_, "refused") => {
                if let Some(p) = self.place(who).take() {
                    p.stop();
                }
                if who == Who::Greeter || self.live.is_some() {
                    return self.fell();
                }
                self.refuse(Refused::from_id(rest));
            }
            _ => {}
        }
        Ok(())
    }

    /// worker 가 끝났다
    fn ended(&mut self, who: Who) -> Result<(), Fail> {
        let Some(mut p) = self.place(who).take() else { return Ok(()) };
        let _ = p.worker.wait();
        match who {
            Who::Greeter => self.fell(),
            Who::Checking => {
                self.refuse(Refused::Broken);
                Ok(())
            }
            Who::Session if self.live.is_some() => self.fell(),
            Who::Session => {
                self.leaving = None;
                if self.greeter.is_some() {
                    // 화면에 나오기 전에 끝났거나, 로그아웃하다 끝났다
                    self.refuse(Refused::Session);
                    self.turn_to_greeter();
                    return Ok(());
                }
                self.start_greeter()
            }
        }
    }

    /// 로그인 화면이 죽었다: 다시 띄운다. 자꾸 죽으면 그만둔다
    fn fell(&mut self) -> Result<(), Fail> {
        // 세션이 있으면 로그인 화면은 없어도 된다
        if self.session.is_some() && self.leaving.is_none() {
            self.turn_to_session();
            return Ok(());
        }
        let now = Instant::now();
        self.fallen.retain(|t| now - *t < WITHIN);
        self.fallen.push_back(now);
        if self.fallen.len() >= TRIES {
            return Err("로그인 화면이 자꾸 끝난다. 그만둔다".into());
        }
        self.start()
    }
}

/// 마지막에 로그인한 사람
fn last() -> String {
    fs::read_to_string(format!("{STATE}/last")).unwrap_or_default().trim().into()
}

/// 폴더 준비. 로그인 화면 계정은 제 집(캐시)에만 쓸 수 있다
fn prepare() -> Result<(), Fail> {
    let greeter = people::find(worker::GREETER).ok_or(format!("계정 {} 가 없다. login/README.md 를 보라", worker::GREETER))?;
    let home = format!("{STATE}/home");
    for dir in [STATE, LOOK, &format!("{LOOK}/seonos"), &home] {
        fs::create_dir_all(dir)?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o755))?;
    }
    chown(&home, Some(greeter.uid), Some(greeter.gid))?;
    Ok(())
}

/// 로그인 화면이 쓸 모습. 받은 글을 그대로 적지 않고, 아는 값만 골라 다시 만든다
fn remember_look(fields: &str) {
    let given = Settings::parse(&fields.replace('\t', "\n"));
    let keep = Settings { mode: given.mode, wallpaper: given.wallpaper, scale: given.scale, blur: given.blur, animations: given.animations, input_method: String::new(), ..Settings::default() };
    let path = format!("{LOOK}/seonos/settings.conf");
    let done = fs::write(format!("{path}.new"), keep.to_string()).and_then(|_| fs::rename(format!("{path}.new"), &path));
    if let Err(e) = done {
        eprintln!("로그인 화면의 모습을 적지 못했다: {e}");
    }
}

/// SIGTERM, SIGINT 를 읽을 수 있는 것으로 바꾼다
fn signals() -> Result<UnixStream, Fail> {
    static TELL: std::sync::OnceLock<UnixStream> = std::sync::OnceLock::new();
    extern "C" fn on(_: libc::c_int) {
        if let Some(s) = TELL.get() {
            // Safety: write 는 신호 안에서 불러도 된다
            unsafe { libc::write(s.as_raw_fd(), [0u8].as_ptr().cast(), 1) };
        }
    }
    let (read, write) = UnixStream::pair()?;
    let _ = TELL.set(write);
    for signal in [libc::SIGTERM, libc::SIGINT] {
        unsafe { libc::signal(signal, on as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
    Ok(read)
}
