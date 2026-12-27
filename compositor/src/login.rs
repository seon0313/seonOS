//! 로그인 화면과 바탕화면 사이를 오간다.
//!
//! 컴포지터가 도는 곳(`Place`)이 셋이고, 화면에서 일어나는 일은 모두 같다:
//! 로그인 요소가 사라짐 → 배경만 → 상단바·독·창이 나타남. 로그아웃하면 거꾸로.
//!
//! - `Window`  - 다른 데스크탑 안의 창 (개발용). 로그인 화면도 바탕화면도 이 컴포지터 하나가 맡고, 비밀번호는 PAM 에 직접 묻는다
//! - `Greeter` - 로그인 화면만 맡는다. 확인과 세션 열기는 서비스(seon-login)가 한다
//! - `Session` - 바탕화면만 맡는다. 뒤에서 준비해 두었다가 화면을 넘겨받으면 나타난다
//!
//! `Window` 는 설치 앱부터 시작할 수도 있다 (`--setup`, setup.rs).
//!
//! 서비스와 주고받는 말은 seon-login 의 `wire`.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use seon_anim::preset;
use seon_ipc::{Curtain, Greeting};
use seon_login::{pam, people, wire::Wire, Person, Refused, Secret};
use smithay::{
    desktop::{layer_map_for_output, LayerSurface},
    reexports::{
        calloop::{
            channel::{Channel, Event, Sender},
            generic::Generic,
            timer::{TimeoutAction, Timer},
            Interest, Mode, PostAction,
        },
        wayland_server::backend::{ClientId, DisconnectReason},
    },
    utils::SERIAL_COUNTER,
};

use crate::{render::plate::has_content, setup::{self, Setup}, Seon};

/// 로그인 화면의 레이어
pub const LAYER: &str = "seon-login";
const GREETER: &str = "seon-greeter";
/// 바탕화면과 함께 시작하는 셸 UI
const SHELL: &[&str] = &["seon-panel", "seon-dock"];

/// 배경만 남은 채 잠깐 머문다: 하나가 다 사라지고 나서 다음이 나타나게
pub const PAUSE: Duration = preset::ms(120);
/// 상단바나 독이 뜨지 않아도 이만큼만 기다린다
const PATIENCE: Duration = Duration::from_secs(10);

pub enum Place {
    Window,
    Greeter(Option<Wire>),
    Session(Option<Wire>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Greeter {
    /// 없다
    None,
    /// 띄웠다. 아직 나타나지 않았다
    Waiting,
    Shown,
    /// 배경만 남기고 사라지는 중
    Leaving,
}

pub struct Login {
    pub place: Place,
    /// 바탕화면(상단바, 독, 창)이 보이나, 언제부터
    pub desktop: bool,
    pub since: Instant,
    greeter: Greeter,
    people: Vec<Person>,
    /// 상단바와 독이 뜨기를 기다리기 시작한 때
    opening: Option<Instant>,
    /// 로그아웃하는 중: 다 사라지면 앱들을 끝낸다
    closing: bool,
    /// 서비스에 준비됐다고 알렸나
    told_ready: bool,
    /// 넘겨받은 화면에 첫 그림이 나갔나
    out: bool,
    /// 바탕화면 그림까지 그려졌다 (백엔드가 알려준다)
    pub painted: bool,
    /// 화면이 우리 것이다 (창 모드에서는 늘)
    pub on_screen: bool,
    pub news: Sender<News>,
    /// 우리가 띄운 프로그램들 (프로세스 그룹). 로그인 화면은 따로
    pub children: Children,
    greeter_pid: Option<u32>,
    /// 설치 앱이 떠 있는 동안 (재시동하거나 로그아웃하면 None)
    pub setup: Option<Setup>,
    /// 설치 앱을 창에서 시험한다: 설정은 임시 파일에 있고, 바깥 데스크톱의 설정은 건드리지 않는다
    pub rehearsal: bool,
}

/// 다른 스레드에서 온 소식
pub enum News {
    /// 비밀번호를 확인했다
    Checked(Result<(), Refused>),
    /// 로그인 화면 프로그램이 끝났다 (프로세스 번호)
    GreeterEnded(u32),
    /// 설치 앱이 끝났다
    SetupEnded(u32),
}

pub type Children = Arc<Mutex<BTreeSet<u32>>>;

impl Login {
    pub fn new(place: Place, desktop: bool, setup: bool, news: Sender<News>) -> Self {
        let on_screen = matches!(place, Place::Window);
        Self {
            place,
            desktop,
            since: Instant::now(),
            greeter: Greeter::None,
            people: vec![],
            opening: None,
            closing: false,
            told_ready: false,
            out: false,
            painted: false,
            on_screen,
            news,
            children: Default::default(),
            greeter_pid: None,
            rehearsal: setup && on_screen,
            setup: setup.then(Setup::default),
        }
    }

    /// 바탕화면이 나타나기 전에 배경만 보이는 시간
    pub fn pause(&self) -> Duration {
        if self.setup.is_some() { setup::ASIDE } else { PAUSE }
    }

    /// 바탕화면 요소가 다 사라지고 잠깐 지났나
    fn cleared(&self, animate: bool) -> bool {
        !self.desktop && (!animate || self.since.elapsed() >= preset::CLOSE.duration + PAUSE)
    }

    /// 서비스에 알린다
    fn tell(&mut self, fields: &[&str]) {
        if let Place::Greeter(Some(w)) | Place::Session(Some(w)) = &mut self.place {
            w.send(fields);
        }
    }

    /// 화면을 넘겨받아도 된다고 서비스에 한 번만 알린다. 화면이 이미 우리 것인가를 돌려준다
    pub fn ready(&mut self) -> bool {
        if !std::mem::replace(&mut self.told_ready, true) {
            self.tell(&["ready"]);
        }
        self.on_screen
    }

    /// 접속한 셸 UI 에 지금까지의 일을 알려줄 줄들
    pub fn story(&self) -> String {
        if self.desktop || self.setup.is_some() {
            return String::new();
        }
        let mut lines = Greeting::Who(self.people.clone()).to_line();
        if self.greeter == Greeter::Shown {
            lines += &Greeting::Appear.to_line();
        }
        lines
    }
}

/// 다른 스레드의 소식과 서비스의 말을 이벤트 루프에 잇는다
pub fn init(state: &mut Seon, news: Channel<News>) {
    let _ = state.loop_handle.insert_source(news, |event, _, state| {
        if let Event::Msg(news) = event {
            match news {
                News::Checked(Ok(())) => state.open_shell(),
                News::Checked(Err(why)) => state.refuse(why),
                News::GreeterEnded(pid) => state.greeter_ended(pid),
                News::SetupEnded(pid) => state.setup_ended(pid),
            }
        }
    });
    let stream = match &state.login.place {
        Place::Greeter(Some(w)) | Place::Session(Some(w)) => w.stream().try_clone().ok(),
        _ => None,
    };
    if let Some(stream) = stream {
        let _ = state.loop_handle.insert_source(Generic::new(stream, Interest::READ, Mode::Level), |_, _, state| {
            let (Place::Greeter(Some(w)) | Place::Session(Some(w))) = &mut state.login.place else { return Ok(PostAction::Remove) };
            let (lines, open) = w.receive();
            for line in lines {
                state.service_says(&line);
            }
            if !open {
                // 서비스가 없어졌다. 로그인 화면은 할 일이 없고, 세션은 로그아웃할 때 끝난다
                if matches!(state.login.place, Place::Greeter(_)) {
                    state.loop_signal.stop();
                }
                return Ok(PostAction::Remove);
            }
            Ok(PostAction::Continue)
        });
    }
}

impl Seon {
    /// 처음 켜졌을 때: 로그인 화면이나 셸을 띄운다
    pub fn start(&mut self) {
        if matches!(self.login.place, Place::Session(_)) {
            // D-Bus 나 systemd 가 대신 띄우는 앱(파일 관리자, 포털)도 이 화면을 찾게. 창 모드에서는 바깥 데스크톱의 것을 건드리지 않는다
            self.spawn("dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XCURSOR_THEME XCURSOR_SIZE");
        }
        match self.login.place {
            Place::Window | Place::Session(_) if self.login.setup.is_some() => self.start_setup(),
            Place::Window if self.login.desktop => self.spawn_shell(),
            Place::Window => self.spawn_greeter(),
            Place::Greeter(_) => self.spawn_greeter(),
            Place::Session(_) => self.open_shell(),
        }
    }

    pub fn spawn_shell(&mut self) {
        for cmd in SHELL {
            self.spawn(cmd);
        }
        let input_method = self.settings.input_method.clone();
        self.spawn(&input_method);
    }

    pub fn spawn_greeter(&mut self) {
        if matches!(self.login.place, Place::Window) {
            self.login.people = people::me().map(|a| a.person).into_iter().collect();
        }
        (self.login.greeter, self.login.told_ready) = (Greeter::Waiting, false);
        let news = self.login.news.clone();
        self.login.greeter_pid = self.spawn_alone(GREETER, move |pid| {
            let _ = news.send(News::GreeterEnded(pid));
        });
    }

    /// 비밀번호가 맞았다: 상단바와 독을 화면 밖에 띄운다. 다 뜨면 `login_tick` 이 이어 간다
    fn open_shell(&mut self) {
        self.login.opening = Some(Instant::now());
        self.spawn_shell();
        let _ = self.loop_handle.insert_source(Timer::from_duration(PATIENCE), |_, _, state| {
            state.redraw();
            TimeoutAction::Drop
        });
    }

    fn greet(&mut self, greeting: Greeting) {
        self.ipc.broadcast(&greeting.to_line());
    }

    fn refuse(&mut self, why: Refused) {
        self.greet(Greeting::Refused(why));
    }

    fn leave_greeter(&mut self) {
        self.login.greeter = Greeter::Leaving;
        // 화면을 넘겨줄 때 포인터가 남지 않게
        if matches!(self.login.place, Place::Greeter(_)) {
            self.cursor.seen = false;
        }
        self.greet(Greeting::Leave);
        self.redraw();
    }

    fn service_says(&mut self, line: &str) {
        let (what, rest) = line.split_once('\t').unwrap_or((line, ""));
        match what {
            "who" => {
                self.login.people = Person::from_fields(rest);
                let who = Greeting::Who(self.login.people.clone());
                self.greet(who);
            }
            "refused" => self.refuse(Refused::from_id(rest)),
            "leave" => self.leave_greeter(),
            _ => {}
        }
    }

    /// 로그인 화면이 비밀번호를 보냈다
    pub fn login_check(&mut self, user: String, password: Secret) {
        if self.login.greeter != Greeter::Shown || self.login.opening.is_some() {
            return;
        }
        match self.login.place {
            Place::Greeter(_) => self.login.tell(&["check", &user, password.reveal()]),
            Place::Window => {
                let news = self.login.news.clone();
                // 틀리면 PAM 이 2초쯤 끈다. 그동안 화면이 멈추지 않게
                std::thread::spawn(move || news.send(News::Checked(pam::check_mine(&user, password))));
            }
            Place::Session(_) => {}
        }
    }

    /// 로그인 요소가 모두 사라졌다
    pub fn login_left(&mut self) {
        if self.login.greeter != Greeter::Leaving {
            return;
        }
        match self.login.place {
            Place::Greeter(_) => self.login.tell(&["left"]),
            Place::Window => self.enter_desktop(),
            Place::Session(_) => {}
        }
    }

    /// 배경만 남은 화면에 상단바, 독, 창이 나타난다
    pub fn enter_desktop(&mut self) {
        (self.login.desktop, self.login.since) = (true, Instant::now());
        self.login.greeter = Greeter::None;
        if let Some(pid) = self.login.greeter_pid.take() {
            terminate(pid);
        }
        self.focus_top_window();
        self.redraw();
    }

    /// 화면이 우리 것이 됐거나 남에게 넘어갔다 (실제 화면에서만)
    pub fn on_screen(&mut self, on: bool) {
        self.login.on_screen = on;
        self.redraw();
    }

    /// 넘겨받은 화면에 첫 그림이 나갔다
    pub fn first_frame_out(&mut self) {
        if std::mem::replace(&mut self.login.out, true) {
            return;
        }
        self.login.tell(&["shown"]);
        if matches!(self.login.place, Place::Session(_)) && self.login.setup.is_none() {
            self.enter_desktop();
        }
    }

    /// 로그아웃할지 묻는 동안 서비스가 로그인 화면을 뒤에서 준비해 둔다 → 하기로 하면 기다림 없이 넘어간다
    pub fn may_log_out(&mut self, may: bool) {
        if self.login.desktop && matches!(self.login.place, Place::Session(_)) {
            self.login.tell(&["may-log-out", if may { "1" } else { "0" }]);
        }
    }

    /// 로그아웃: 창과 셸이 사라지고 배경만 남으면 로그인 화면으로
    pub fn log_out(&mut self) {
        if !self.login.desktop {
            return;
        }
        (self.login.desktop, self.login.since) = (false, Instant::now());
        self.login.closing = true;
        self.leave_setup();
        self.set_launcher(false);
        self.clear_focus();
        match self.login.place {
            Place::Window => self.spawn_greeter(),
            Place::Session(Some(_)) => {
                self.cursor.seen = false;
                self.login.tell(&["log-out"]);
            }
            _ => {}
        }
        // 다 사라진 뒤에 할 일은 `login_tick` 이 한다
        let wait = preset::CLOSE.duration + PAUSE + Duration::from_millis(5);
        let _ = self.loop_handle.insert_source(Timer::from_duration(wait), |_, _, state| {
            state.redraw();
            TimeoutAction::Drop
        });
        self.redraw();
    }

    /// 매번 이벤트를 처리한 뒤: 기다리던 것이 됐으면 다음으로
    pub fn login_tick(&mut self) {
        self.setup_tick();
        if self.login.desktop {
            return;
        }
        let cleared = self.login.cleared(self.settings.animations);
        let up = |s: &Self, name: &str| s.layer(name).is_some_and(|l| has_content(&l));

        // 로그아웃: 배경만 남았다
        if self.login.closing && cleared {
            self.login.closing = false;
            self.close_everything();
            match self.login.place {
                Place::Session(None) => self.loop_signal.stop(),
                _ => self.login.tell(&["gone"]),
            }
        }

        // 로그인 화면이 그려졌다 → 화면이 우리 것이면 나타나고, 아니면 넘겨 달라고 한다
        if self.login.greeter == Greeter::Waiting && self.login.painted && up(self, LAYER) {
            if self.login.ready() && cleared {
                self.login.greeter = Greeter::Shown;
                self.focus_greeter();
                self.greet(Greeting::Appear);
                self.redraw();
            }
        }

        // 비밀번호가 맞아서 띄운 상단바와 독이 그려졌다
        if let Some(since) = self.login.opening {
            if self.login.painted && SHELL.iter().all(|name| up(self, name)) || since.elapsed() >= PATIENCE {
                self.login.opening = None;
                match self.login.place {
                    Place::Window => self.leave_greeter(),
                    _ => self.login.tell(&["ready"]),
                }
            }
        }
    }

    /// 로그인 화면이 죽었다. 창 모드에서는 다시 띄우고, 서비스가 있으면 끝내서 서비스가 다시 띄우게 한다
    fn greeter_ended(&mut self, pid: u32) {
        // 우리가 끝낸 것이면 greeter_pid 는 이미 비었거나 다음 것이다
        if self.login.greeter_pid != Some(pid) {
            return;
        }
        self.login.greeter_pid = None;
        if self.login.greeter == Greeter::Leaving {
            return self.login_left();
        }
        match self.login.place {
            Place::Window => {
                // 뜨자마자 죽는다면 숨 돌릴 틈을 둔다
                let _ = self.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, state| {
                    if !state.login.desktop && state.login.greeter_pid.is_none() {
                        state.spawn_greeter();
                    }
                    TimeoutAction::Drop
                });
            }
            _ => self.loop_signal.stop(),
        }
    }

    /// 컴포지터가 끝날 때: 띄운 것들도 끝낸다
    pub fn finish(&mut self) {
        for pid in std::mem::take(&mut *self.login.children.lock().unwrap()).into_iter().chain(self.login.greeter_pid.take()).chain(self.login.setup.take().and_then(|s| s.pid)) {
            terminate(pid);
        }
    }

    /// 로그인 화면도 내 배경과 색 모드로 뜨게 서비스에 알려 둔다
    pub fn share_look(&mut self) {
        let text = self.settings.to_string();
        let mut fields = vec!["look"];
        fields.extend(text.lines());
        if matches!(self.login.place, Place::Session(_)) {
            self.login.tell(&fields);
        }
    }

    /// 로그아웃: 로그인 화면 말고는 모두 끝낸다
    pub fn close_everything(&mut self) {
        for pid in std::mem::take(&mut *self.login.children.lock().unwrap()) {
            terminate(pid);
        }
        let clients = self.display_handle.backend_handle();
        let mut all: Vec<ClientId> = vec![];
        clients.with_all_clients(|id| all.push(id));
        for id in all {
            let pid = clients.get_client_credentials(id.clone()).ok().map(|c| c.pid as u32);
            if pid.is_none() || pid != self.login.greeter_pid {
                clients.kill_client(id, DisconnectReason::ConnectionClosed);
            }
        }
        self.minimized.clear();
        self.curtain = Curtain::None;
        self.focus_greeter();
    }

    pub fn layer(&self, namespace: &str) -> Option<LayerSurface> {
        let map = layer_map_for_output(self.space.outputs().next()?);
        let layer = map.layers().find(|l| l.namespace() == namespace).cloned();
        layer
    }

    /// 로그인 화면이 있으면 키보드는 늘 그쪽으로. 있었나
    pub fn focus_greeter(&mut self) -> bool {
        let Some(layer) = self.layer(LAYER).filter(|_| self.login.greeter != Greeter::None) else { return false };
        let surface = layer.wl_surface().clone();
        if self.seat.get_keyboard().unwrap().current_focus().as_ref() != Some(&surface) {
            self.set_keyboard_focus(Some(surface), SERIAL_COUNTER.next_serial());
        }
        true
    }
}

/// 프로그램과 그것이 띄운 것까지 끝내라고 한다
pub fn terminate(pid: u32) {
    // Safety: 우리가 만든 프로세스 그룹
    unsafe { libc::kill(-(pid as libc::pid_t), libc::SIGTERM) };
}
