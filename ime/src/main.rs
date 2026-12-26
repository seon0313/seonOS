//! seonOS 한글 입력기. 컴포지터가 함께 띄우고, 입력 칸이 있는 앱이면 어디서나 두벌식으로 조합한다.
//!
//!   한/영, 오른쪽 Alt, Shift+Space - 한글 ↔ 영문
//!
//!   typing.rs - 키 하나마다 무엇을 할지 (화면과 상관없는 순수 계산)
//!   (이 파일) - Wayland 연결 (input-method-v2, virtual-keyboard-v1)
//!
//! 입력 칸에 커서가 있는 동안만 키보드를 넘겨받는다. 한글이 아닌 키는 그대로 앱에 돌려준다.
//! 다른 칸으로 옮겨 가는 짧은 사이에 친 키는 모아 두었다가 새 칸에 넣는다 (런처를 열자마자 친 글자가 사라지지 않게).
//! 다른 입력기(fcitx5, kime 등)를 쓰려면 설정 파일의 `input_method` 에 그 명령을 적는다.

mod typing;

use std::time::{Duration, Instant};

use rustix::event::{poll, PollFd, PollFlags};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_keyboard::KeyState, wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{delegate_noop, Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::ContentPurpose;
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2::{self as grab, ZwpInputMethodKeyboardGrabV2 as Grab},
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2 as Manager,
    zwp_input_method_v2::{self as method, ZwpInputMethodV2 as Method},
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as KeysManager, zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as Keys,
};

use typing::{Reply, Typing};

/// 키보드에서 온 것
#[derive(Clone, Copy)]
enum Input {
    Key { time: u32, key: u32, pressed: bool },
    Modifiers { depressed: u32, latched: u32, locked: u32, group: u32 },
}

/// 입력 칸에서 나온 뒤 새 칸을 기다리는 시간
const HANDOVER: Duration = Duration::from_millis(120);

struct Ime {
    method: Method,
    /// 앱에 키를 돌려주는 길
    keys: Keys,
    grab: Option<Grab>,
    typing: Typing,
    /// 입력 칸에 커서가 있나 (다음 done 에 적용할 값, 새로 켜졌나)
    active: bool,
    next: bool,
    fresh: bool,
    /// 새 칸을 기다리는 동안 모아 둔 키와, 그만 기다릴 때
    waiting: Vec<Input>,
    leave: Option<Instant>,
    /// 받은 done 의 수
    serial: u32,
    /// 누르고 있는 키의 반복: 기다리는 시간, 간격
    delay: Duration,
    every: Duration,
    held: Option<(u32, Instant)>,
    clock: Instant,
    running: bool,
}

impl Ime {
    /// 정해진 글자와 조합 중인 글자를 앱에 보낸다
    fn show(&mut self, done: Option<char>) {
        if let Some(c) = done {
            self.method.commit_string(c.to_string());
        }
        let text = self.typing.preedit().map(String::from).unwrap_or_default();
        let end = text.len() as i32;
        self.method.set_preedit_string(text, end, end);
        self.method.commit(self.serial);
    }

    fn input(&mut self, input: Input) {
        if self.leave.is_some() {
            self.waiting.push(input);
            return;
        }
        match input {
            Input::Key { time, key, pressed } => self.key(time, key, pressed),
            Input::Modifiers { depressed, latched, locked, group } => {
                let depressed = self.typing.modifiers(depressed);
                self.keys.modifiers(depressed, latched, locked, group);
            }
        }
    }

    /// 새 칸이 없다: 모아 둔 키를 그대로 돌려주고 키보드를 놓는다
    fn let_go(&mut self) {
        self.leave = None;
        let hangul = std::mem::take(&mut self.typing.hangul);
        self.empty_queue();
        // 기다리는 동안 한/영을 눌렀으면 그것도 센다
        self.typing.hangul ^= hangul;
        if let Some(g) = self.grab.take() {
            g.release();
        }
    }

    fn empty_queue(&mut self) {
        for input in std::mem::take(&mut self.waiting) {
            self.input(input);
        }
    }

    fn key(&mut self, time: u32, key: u32, pressed: bool) {
        self.held = None;
        if !pressed {
            if !self.typing.released(key) {
                self.keys.key(time, key, 0);
            }
            return;
        }
        let reply = self.typing.pressed(key);
        self.answer(time, key, reply, self.delay);
    }

    fn answer(&mut self, time: u32, key: u32, reply: Reply, again: Duration) {
        match reply {
            Reply::Text(done) => {
                self.show(done);
                if !self.every.is_zero() {
                    self.held = Some((key, Instant::now() + again));
                }
            }
            Reply::Pass(done) => {
                if done.is_some() {
                    self.show(done);
                }
                self.keys.key(time, key, 1);
            }
            Reply::Taken(done) => {
                if done.is_some() {
                    self.show(done);
                }
            }
        }
    }

    /// 누르고 있던 키를 다시 누른 것으로
    fn repeat(&mut self) {
        let Some((key, at)) = self.held.filter(|h| h.1 <= Instant::now()) else { return };
        self.held = None;
        let reply = self.typing.pressed(key);
        self.answer(self.clock.elapsed().as_millis() as u32, key, reply, self.every.saturating_sub(at.elapsed()));
    }

    /// 앱이 보낸 상태를 적용
    fn done(&mut self, qh: &QueueHandle<Self>) {
        self.serial = self.serial.wrapping_add(1);
        if std::mem::take(&mut self.fresh) || self.active != self.next {
            self.typing.reset();
            self.held = None;
        }
        self.active = self.next;
        if self.active {
            if self.grab.is_none() {
                self.grab = Some(self.method.grab_keyboard(qh, ()));
            }
            self.leave = None;
            self.empty_queue();
        } else if self.grab.is_some() && self.leave.is_none() {
            self.leave = Some(Instant::now() + HANDOVER);
        }
    }
}

impl Dispatch<Method, ()> for Ime {
    fn event(ime: &mut Self, _: &Method, event: method::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        match event {
            method::Event::Activate => {
                (ime.next, ime.fresh) = (true, true);
                ime.typing.secret = false;
            }
            method::Event::Deactivate => ime.next = false,
            method::Event::ContentType { purpose, .. } => {
                ime.typing.secret = matches!(purpose, WEnum::Value(ContentPurpose::Password | ContentPurpose::Pin));
            }
            method::Event::Done => ime.done(qh),
            method::Event::Unavailable => {
                eprintln!("seon-ime: 다른 입력기가 이미 켜져 있어 끝냅니다");
                ime.running = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<Grab, ()> for Ime {
    fn event(ime: &mut Self, grab: &Grab, event: grab::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        // 이미 놓은 키보드로 뒤늦게 온 것
        let ours = ime.grab.as_ref() == Some(grab);
        match event {
            grab::Event::Keymap { format, fd, size } => {
                use std::os::fd::AsFd;
                ime.keys.keymap(format.into(), fd.as_fd(), size);
            }
            grab::Event::Key { time, key, state, .. } if ours => {
                ime.input(Input::Key { time, key, pressed: state == WEnum::Value(KeyState::Pressed) });
            }
            grab::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } if ours => {
                ime.input(Input::Modifiers { depressed: mods_depressed, latched: mods_latched, locked: mods_locked, group });
            }
            grab::Event::RepeatInfo { rate, delay } => {
                ime.every = if rate > 0 { Duration::from_millis(1000 / rate as u64) } else { Duration::ZERO };
                ime.delay = Duration::from_millis(delay.max(0) as u64);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Ime {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(Ime: ignore WlSeat);
delegate_noop!(Ime: Manager);
delegate_noop!(Ime: KeysManager);
delegate_noop!(Ime: Keys);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Ime>(&connection)?;
    let qh = queue.handle();
    let seat: WlSeat = globals.bind(&qh, 1..=7, ())?;
    let method = globals.bind::<Manager, _, _>(&qh, 1..=1, ())?.get_input_method(&seat, &qh, ());
    let keys = globals.bind::<KeysManager, _, _>(&qh, 1..=1, ())?.create_virtual_keyboard(&seat, &qh, ());
    let mut ime = Ime {
        method,
        keys,
        grab: None,
        typing: Typing::default(),
        active: false,
        next: false,
        fresh: false,
        waiting: vec![],
        leave: None,
        serial: 0,
        delay: Duration::from_millis(200),
        every: Duration::from_millis(40),
        held: None,
        clock: Instant::now(),
        running: true,
    };
    while ime.running {
        queue.dispatch_pending(&mut ime)?;
        ime.repeat();
        if ime.leave.is_some_and(|at| at <= Instant::now()) {
            ime.let_go();
        }
        queue.flush()?;
        let Some(read) = queue.prepare_read() else { continue };
        // 누르고 있는 키도 기다리는 것도 없으면 소식이 올 때까지 잔다
        let wait = ime.held.map(|h| h.1).into_iter().chain(ime.leave).min().map(|at| at.saturating_duration_since(Instant::now()));
        let wait = wait.map(|w| w.try_into()).transpose()?;
        let ready = {
            let fd = read.connection_fd();
            match poll(&mut [PollFd::new(&fd, PollFlags::IN)], wait.as_ref()) {
                Ok(n) => n > 0,
                Err(rustix::io::Errno::INTR) => false,
                Err(e) => return Err(e.into()),
            }
        };
        if ready {
            read.read()?;
        }
    }
    Ok(())
}
