//! 로그인 화면. 컴퓨터를 켠 뒤와 로그아웃한 뒤에 똑같은 것이 뜬다.
//!
//! 배경 위에 시각, 로고, 이름, 비밀번호 칸만 바로 놓는다. 배경은 컴포지터가 그리므로, 이 요소들이 사라지면 배경만 남는다.
//! 비밀번호는 컴포지터에 소켓으로 넘기고, 확인은 PAM 이 한다. 여기서는 확인하러 보내자마자 지운다.
//!
//!   part.rs  - 요소마다 나타나고 사라지는 움직임
//!   glass.rs - 비밀번호 칸의 바탕
//!   view.rs  - 배치와 그리기

mod glass;
mod part;
mod view;

use std::time::{Duration, Instant};

use chrono::Timelike;
use iced::futures::{channel::mpsc, stream, Stream, StreamExt};
use iced::keyboard::{key::Named, Key};
use iced::{widget, Color, Event, Subscription, Task};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use seon_config::Settings as Config;
use seon_ipc::{client, Greeting, Request};
use seon_login::{Person, Refused, Secret};

pub const LAYER: &str = "seon-login";

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Config(Config),
    Login(Greeting),
    Typed(Secret),
    Enter,
    /// 다음 사람 (1) / 앞 사람 (-1)
    Person(i32),
    /// 요소가 모두 사라졌다
    Left,
    Minute,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Idle,
    Checking,
    Refused(Refused),
}

struct Login {
    config: Config,
    people: Vec<Person>,
    who: usize,
    password: Secret,
    /// 확인하는 동안 보여줄 점의 수 (비밀번호는 이미 지웠다)
    sent: usize,
    phase: Phase,
    /// 나타나 있다 (배경만 남기고 사라질 때도 쓰던 모습 그대로 옅어지게 phase 와 따로)
    shown: bool,
    refused: Option<Instant>,
}

fn field() -> widget::Id {
    widget::Id::new("password")
}

fn main() -> Result<(), iced_layershell::Error> {
    let mut app = iced_layershell::application(
        || {
            let config = Config::load();
            seon_ui::motion::set_enabled(config.animations);
            Login { config, people: vec![], who: 0, password: Secret::default(), sent: 0, phase: Phase::Idle, shown: false, refused: None }
        },
        || LAYER.into(),
        update,
        view::view,
    )
    .theme(|l: &Login| seon_ui::theme(l.config.mode))
    .style(|l, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: seon_theme::login::ink(l.config.mode).text.into() })
    .subscription(|_| Subscription::batch([Subscription::run(events), iced::event::listen_with(keys)]))
    .settings(Settings {
        layer_settings: LayerShellSettings {
            anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
            layer: Layer::Overlay,
            size: Some((0, 0)),
            exclusive_zone: -1,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..Default::default()
        },
        ..Default::default()
    })
    .default_font(seon_theme::font::DEFAULT);
    for f in seon_theme::font::FILES {
        app = app.font(*f);
    }
    app.run()
}

fn update(login: &mut Login, msg: Message) -> Task<Message> {
    // 확인하는 동안에는 아무것도 받지 않는다
    let open = login.shown && login.phase != Phase::Checking;
    match msg {
        Message::Typed(password) if open => {
            login.password = password;
            login.phase = Phase::Idle;
        }
        Message::Enter if open && !login.password.is_empty() => {
            let Some(person) = login.people.get(login.who) else { return Task::none() };
            login.sent = login.password.reveal().chars().count();
            client::send(Request::LoginCheck(person.user.clone(), std::mem::take(&mut login.password)));
            login.phase = Phase::Checking;
        }
        Message::Person(step) if open && login.people.len() > 1 => {
            login.who = (login.who as i32 + step).rem_euclid(login.people.len() as i32) as usize;
            login.password = Secret::default();
            login.phase = Phase::Idle;
            return widget::operation::focus(field());
        }
        Message::Login(Greeting::Who(people)) => (login.people, login.who) = (people, 0),
        Message::Login(Greeting::Appear) => {
            login.shown = true;
            return widget::operation::focus(field());
        }
        Message::Login(Greeting::Refused(why)) => {
            (login.phase, login.sent) = (Phase::Refused(why), 0);
            login.refused = (why == Refused::Wrong).then(Instant::now);
            return widget::operation::focus(field());
        }
        Message::Login(Greeting::Leave) => {
            login.shown = false;
            return Task::perform(tokio::time::sleep(part::gone()), |_| Message::Left);
        }
        Message::Left => client::send(Request::LoginLeft),
        Message::Config(config) => {
            seon_ui::motion::set_enabled(config.animations);
            login.config = config;
        }
        _ => {}
    }
    Task::none()
}

/// 위아래 화살표로 사람 고르기 (비밀번호 칸은 이 키를 쓰지 않는다)
fn keys(event: Event, _: iced::event::Status, _: iced::window::Id) -> Option<Message> {
    use iced::keyboard::Event::KeyPressed;
    match event {
        Event::Keyboard(KeyPressed { key: Key::Named(Named::ArrowDown), .. }) => Some(Message::Person(1)),
        Event::Keyboard(KeyPressed { key: Key::Named(Named::ArrowUp), .. }) => Some(Message::Person(-1)),
        _ => None,
    }
}

fn events() -> impl Stream<Item = Message> {
    let (tx, rx) = mpsc::unbounded();
    let config = tx.clone();
    seon_config::watch(move |c| config.unbounded_send(Message::Config(c)).is_ok());
    client::run(vec![], move |event| match event {
        seon_ipc::Event::Login(greeting) => tx.unbounded_send(Message::Login(greeting)).is_ok(),
        _ => true,
    });
    stream::select(rx, minutes().boxed())
}

/// 분이 바뀔 때마다. 잠자기에서 깨어나도 늦지 않게 10초마다 확인한다
fn minutes() -> impl Stream<Item = Message> {
    let minute = || chrono::Local::now().timestamp() / 60;
    stream::unfold(minute(), move |last| async move {
        loop {
            let left = 60 - chrono::Local::now().second() as u64;
            tokio::time::sleep(Duration::from_secs(left.min(10)) + Duration::from_millis(5)).await;
            if minute() != last {
                return Some((Message::Minute, minute()));
            }
        }
    })
}
