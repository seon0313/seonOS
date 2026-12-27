//! 설치 앱의 상태와 할 일. 실제로 하는 일은 모두 실행부에 시킨다.

use std::time::{Duration, Instant};

use iced::futures::channel::mpsc::{self, UnboundedReceiver};
use iced::futures::Stream;
use iced::keyboard::{self, key::Named, Key};
use iced::{widget, Event, Subscription, Task};
use iced_layershell::to_layer_message;
use seon_anim::preset::{self, ms};
use seon_config::{ButtonSide, Mode, Settings, Wallpaper};
use seon_ipc::{client, Request, Setup as Say};
use seon_login::Secret;

use crate::engine::{self, Disk, Engine, Kind, Network, News, Order, Phase, Plan, Way, ROOM};
use crate::intro::Intro;
use crate::LAYER;

/// 독에 들어간 뒤 이름이 떴다가 지는 때
const TAG_IN: Duration = ms(620);
const TAG_OUT: Duration = ms(3400);
/// 재시동 화면이 까맣게 된 뒤에 화면 배율을 바꾼다
const DARK: Duration = ms(900);
/// 로그는 마지막 몇 줄만
const LOG: usize = 3;

const NAME: &str = "seonOS 설치";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Choose,
    Wifi,
    Look,
    Display,
    Account,
    Disk,
    Confirm,
    Install,
}

/// 단계 표시에 나오는 것
pub const STEPS: [Page; 6] = [Page::Wifi, Page::Look, Page::Display, Page::Account, Page::Disk, Page::Confirm];

impl Page {
    pub fn step(self) -> Option<usize> {
        STEPS.iter().position(|p| *p == self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    User,
    Password,
    Again,
    Host,
}

impl Field {
    pub const ALL: [Field; 5] = [Field::Name, Field::User, Field::Password, Field::Again, Field::Host];

    pub fn id(self) -> &'static str {
        ["name", "user", "password", "again", "host"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Failed { erased: bool },
}

#[to_layer_message]
#[derive(Debug, Clone)]
pub enum Message {
    Config(Settings),
    Said(Say),
    News(News),
    /// Welcome 을 쓰는 동안 눌렀다
    Skip,
    Try,
    /// 독으로 들어가기
    Tuck,
    Go(Page),
    Back,
    Next,
    /// 확인 화면에서 한 곳만 고치러 가기
    Fix(Page),
    Pick(String),
    Key(Secret),
    Join,
    Mode(Mode),
    Wallpaper(Wallpaper),
    Scale(f64),
    Side(ButtonSide),
    Typed(Field, Secret),
    Disk(String),
    Way(Way),
    /// 지울지 묻는 창을 닫는다
    Cancel,
    Erase,
    Retry,
    /// 실패한 뒤 다른 디스크 고르기
    Another,
    Log,
    End { restart: bool },
    /// 까맣게 된 뒤
    Ended { restart: bool },
    /// 독의 말풍선 (몇 번째로 들어갔을 때의 것인지)
    Tag(u32, bool),
    /// 신호등에 마우스가 올라왔나
    Lights(bool),
    Pressed(Named),
    Nothing,
}

pub struct Setup {
    pub config: Settings,
    engine: Box<dyn Engine>,
    pub intro: Intro,
    pub page: Page,
    /// 단계가 옆으로 넘어가나 (독에서 다시 열며 바뀌는 것은 바로)
    pub slide: bool,
    /// 바탕화면이 있다 / 독에 들어가 있다 / 독에서 다시 나온 적이 있다 (그때부터 창 단추가 있다)
    pub desk: bool,
    pub docked: bool,
    pub been: bool,
    tucks: u32,
    pub lights: bool,

    pub networks: Vec<Network>,
    pub network: Option<String>,
    /// 비밀번호를 묻고 있는 네트워크
    pub asking: Option<String>,
    pub key: Secret,
    pub key_wrong: bool,
    pub joining: bool,

    pub scale: f64,
    fields: [Secret; 5],
    /// 다음으로 가려다 막혔다 → 틀린 칸을 알려준다
    pub touched: bool,

    pub disks: Vec<Disk>,
    /// 디스크를 다 찾아봤다
    pub looked: bool,
    pub disk: Option<String>,
    pub way: Way,
    /// 확인 화면에서 고치러 왔다 → 끝나면 확인 화면으로
    pub fixing: bool,
    /// 지울지 묻는 중
    pub sure: bool,

    pub percent: f32,
    pub phase: Phase,
    pub outcome: Option<(Outcome, Instant)>,
    pub log: Vec<String>,
    pub show_log: bool,
    ending: bool,
}

/// 접속한 곳들에서 오는 것
static NEWS: std::sync::Mutex<Option<UnboundedReceiver<News>>> = std::sync::Mutex::new(None);

#[allow(clippy::new_without_default)]
impl Setup {
    pub fn new() -> Self {
        let config = Settings::load();
        seon_ui::motion::set_enabled(config.animations);
        let (tx, rx) = mpsc::unbounded();
        *NEWS.lock().unwrap() = Some(rx);
        let mut engine = engine::start(tx);
        engine.order(Order::Networks);
        engine.order(Order::Disks);
        let mut fields: [Secret; 5] = Default::default();
        fields[Field::Host as usize] = Secret::new("seonos".into());
        Self {
            scale: config.scale,
            config,
            engine,
            intro: Intro::WAITING,
            page: Page::Choose,
            slide: true,
            desk: false,
            docked: false,
            been: false,
            tucks: 0,
            lights: false,
            networks: vec![],
            network: None,
            asking: None,
            key: Secret::default(),
            key_wrong: false,
            joining: false,
            fields,
            touched: false,
            disks: vec![],
            looked: false,
            disk: None,
            way: Way::Free,
            fixing: false,
            sure: false,
            percent: 0.0,
            phase: Phase::Disk,
            outcome: None,
            log: vec![],
            show_log: false,
            ending: false,
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([Subscription::run(events), Subscription::run(news), iced::event::listen_with(keys)])
    }

    // ── 화면이 묻는 것

    pub fn field(&self, field: Field) -> &str {
        self.fields[field as usize].reveal()
    }

    /// 이 칸이 틀린 까닭
    pub fn wrong(&self, field: Field) -> Option<&'static str> {
        let value = self.field(field);
        let lower = |c: char| c.is_ascii_lowercase();
        let plain = |s: &str, more: &[char]| s.chars().all(|c| lower(c) || c.is_ascii_digit() || more.contains(&c));
        match field {
            Field::Name => value.trim().is_empty().then_some("이름을 입력하십시오."),
            Field::User if value.is_empty() => Some("계정 이름을 입력하십시오."),
            Field::User if !value.starts_with(lower) => Some("영문 소문자로 시작해야 합니다."),
            Field::User if !plain(value, &['_', '-']) => Some("영문 소문자와 숫자만 사용할 수 있습니다."),
            Field::Password => value.is_empty().then_some("비밀번호를 입력하십시오."),
            Field::Again => (value != self.field(Field::Password)).then_some("비밀번호가 일치하지 않습니다."),
            Field::Host => (value.is_empty() || value.starts_with('-') || !plain(value, &['-'])).then_some("영문 소문자와 숫자만 사용할 수 있습니다."),
            Field::User => None,
        }
    }

    pub fn chosen(&self) -> Option<&Disk> {
        self.disks.iter().find(|d| Some(&d.id) == self.disk.as_ref())
    }

    /// 빈 공간에 설치할 수 있나
    pub fn has_room(disk: &Disk) -> bool {
        disk.parts.iter().any(|p| p.kind == Kind::Free && p.bytes >= ROOM) && disk.parts.iter().any(|p| p.kind != Kind::Free)
    }

    pub fn installing(&self) -> bool {
        self.page == Page::Install && self.outcome.is_none()
    }

    // ── 할 일

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Config(c) => {
                seon_ui::motion::set_enabled(c.animations);
                self.config = c;
            }
            Message::Said(said) => return self.said(said),
            Message::News(news) => return self.news(news),
            Message::Skip => self.intro.skip(Instant::now()),
            Message::Try => {
                self.desk = true;
                client::send(Request::Setup(Say::Desktop));
                return self.tuck();
            }
            Message::Tuck => return self.tuck(),
            Message::Go(page) => return self.go(page),
            Message::Back => {
                let step = self.page.step().unwrap_or(0);
                return self.go(if step == 0 { Page::Choose } else { STEPS[step - 1] });
            }
            Message::Next => return self.next(),
            Message::Fix(page) => {
                self.fixing = true;
                return self.go(page);
            }
            Message::Pick(name) => return self.pick(name),
            Message::Key(key) => (self.key, self.key_wrong) = (key, false),
            Message::Join => {
                if let Some(name) = self.asking.clone().filter(|_| !self.joining && !self.key.is_empty()) {
                    (self.joining, self.key_wrong) = (true, false);
                    self.engine.order(Order::Join(name, self.key.clone()));
                }
            }
            Message::Mode(mode) => self.edit(|c| c.mode = mode),
            Message::Wallpaper(w) => self.edit(|c| c.wallpaper = w),
            Message::Side(side) => self.edit(|c| c.buttons = side),
            Message::Scale(scale) => self.scale = scale,
            Message::Typed(field, value) => self.fields[field as usize] = value,
            Message::Disk(id) => {
                self.disk = Some(id);
                self.way = if self.chosen().is_some_and(Self::has_room) { Way::Free } else { Way::Erase };
            }
            Message::Way(way) => self.way = way,
            Message::Cancel => self.sure = false,
            Message::Erase => return self.install(),
            Message::Retry => return self.install(),
            Message::Another => {
                // 지워졌을 수 있으니 다시 읽는다
                self.engine.order(Order::Disks);
                self.disk = None;
                return self.go(Page::Disk);
            }
            Message::Log => self.show_log = !self.show_log,
            Message::End { restart } => {
                if !std::mem::replace(&mut self.ending, true) {
                    client::send(Request::Setup(Say::End { restart }));
                }
            }
            Message::Ended { restart } => {
                // 설치한 seonOS 로 다시 켠 셈이므로 고른 배율로
                if restart && matches!(self.outcome, Some((Outcome::Done, _))) {
                    let scale = self.scale;
                    self.edit(|c| c.scale = scale);
                }
                self.engine.order(if restart { Order::Restart } else { Order::Off });
            }
            Message::Tag(tucks, on) => {
                if self.docked && tucks == self.tucks {
                    self.tag(if on { NAME } else { "" });
                }
            }
            Message::Lights(on) => self.lights = on,
            Message::Pressed(Named::Escape) => self.sure = false,
            Message::Pressed(Named::Tab) if !self.docked => return widget::operation::focus_next(),
            _ => {}
        }
        Task::none()
    }

    fn said(&mut self, said: Say) -> Task<Message> {
        match said {
            Say::Appear => self.intro = Intro::begin(Instant::now()),
            Say::Show => self.open(),
            Say::Hide if self.desk && !self.docked => return self.tuck(),
            Say::End { restart } => {
                self.ending = true;
                let wait = if seon_ui::motion::enabled() { DARK } else { Duration::ZERO };
                return Task::perform(tokio::time::sleep(wait), move |_| Message::Ended { restart });
            }
            _ => {}
        }
        Task::none()
    }

    fn news(&mut self, news: News) -> Task<Message> {
        match news {
            News::Networks(list) => self.networks = list,
            News::Joined(name) => {
                (self.network, self.asking, self.joining) = (Some(name), None, false);
                self.key = Secret::default();
            }
            News::NotJoined => {
                (self.joining, self.key_wrong) = (false, true);
                return widget::operation::focus(widget::Id::new("key"));
            }
            News::Disks(disks) => {
                (self.disks, self.looked) = (disks, true);
                if self.chosen().is_none() {
                    self.disk = None;
                }
            }
            News::Progress { percent, phase } if self.installing() => {
                let whole = self.percent as u32;
                (self.percent, self.phase) = (percent, phase);
                if self.docked && whole != percent as u32 {
                    self.tag("");
                }
            }
            News::Log(line) => {
                self.log.push(line);
                let extra = self.log.len().saturating_sub(LOG);
                self.log.drain(..extra);
            }
            News::Done if self.installing() => {
                self.percent = 100.0;
                self.finish(Outcome::Done);
            }
            News::Failed { erased } if self.installing() => self.finish(Outcome::Failed { erased }),
            _ => {}
        }
        Task::none()
    }

    fn finish(&mut self, outcome: Outcome) {
        self.outcome = Some((outcome, Instant::now()));
        if self.docked {
            // 열어 볼 때까지 떠 있다
            self.tucks += 1;
            self.tag(if outcome == Outcome::Done { "설치 완료" } else { "설치 실패" });
        }
    }

    /// 설정을 바로 바꾼다. 뒤의 배경과 독도 따라 바뀐다
    fn edit(&mut self, change: impl Fn(&mut Settings)) {
        change(&mut self.config);
        if let Err(e) = Settings::edit(change) {
            eprintln!("설정 저장 실패: {e}");
        }
    }

    fn go(&mut self, page: Page) -> Task<Message> {
        (self.page, self.slide) = (page, true);
        (self.asking, self.key_wrong) = (None, false);
        if page == Page::Account && self.field(Field::Name).is_empty() {
            return widget::operation::focus(widget::Id::new(Field::Name.id()));
        }
        Task::none()
    }

    fn next(&mut self) -> Task<Message> {
        match self.page {
            Page::Account if Field::ALL.iter().any(|f| self.wrong(*f).is_some()) => {
                self.touched = true;
                Task::none()
            }
            Page::Disk if self.disk.is_none() => Task::none(),
            Page::Confirm if self.way == Way::Erase => {
                self.sure = true;
                Task::none()
            }
            Page::Confirm => self.install(),
            _ if std::mem::take(&mut self.fixing) => self.go(Page::Confirm),
            page => match page.step() {
                Some(i) if i + 1 < STEPS.len() => self.go(STEPS[i + 1]),
                _ => Task::none(),
            },
        }
    }

    fn pick(&mut self, name: String) -> Task<Message> {
        if self.network.as_ref() == Some(&name) || self.joining {
            return Task::none();
        }
        let locked = self.networks.iter().any(|n| n.name == name && n.locked);
        (self.key, self.key_wrong) = (Secret::default(), false);
        if !locked {
            self.asking = None;
            self.engine.order(Order::Join(name, Secret::default()));
            return Task::none();
        }
        if self.asking.as_ref() == Some(&name) {
            self.asking = None;
            return Task::none();
        }
        self.asking = Some(name);
        widget::operation::focus(widget::Id::new("key"))
    }

    fn install(&mut self) -> Task<Message> {
        let Some(disk) = self.disk.clone().filter(|_| !self.installing()) else { return Task::none() };
        let text = |f| self.field(f).trim().to_owned();
        let plan = Plan {
            disk,
            way: self.way,
            name: text(Field::Name),
            user: text(Field::User),
            password: self.fields[Field::Password as usize].clone(),
            host: text(Field::Host),
            timezone: crate::pages::TIMEZONE.0.into(),
            mode: self.config.mode,
            wallpaper: self.config.wallpaper,
            scale: self.scale,
            buttons: self.config.buttons,
        };
        (self.sure, self.percent, self.phase, self.outcome) = (false, 0.0, Phase::Disk, None);
        (self.log, self.show_log) = (vec![], false);
        self.engine.order(Order::Install(Box::new(plan)));
        self.go(Page::Install)
    }

    /// 독의 말풍선과 막대. 설치하는 중이면 퍼센트
    fn tag(&self, text: &str) {
        let busy = self.docked && self.installing();
        let tag = if busy { format!("{}%", self.percent as u32) } else { text.into() };
        let failed = matches!(self.outcome, Some((Outcome::Failed { .. }, _)));
        let progress = (self.docked && self.page == Page::Install && !failed).then_some(self.percent / 100.0);
        client::send(Request::Setup(Say::Dock { tag, progress }));
    }

    /// 창이 독으로 들어간다
    fn tuck(&mut self) -> Task<Message> {
        if !self.desk {
            // 설치하면서 바탕화면 보기
            self.desk = true;
            client::send(Request::Setup(Say::Desktop));
        }
        if std::mem::replace(&mut self.docked, true) {
            return Task::none();
        }
        (self.lights, self.sure) = (false, false);
        self.tucks += 1;
        client::send(Request::Hide(LAYER.into()));
        if self.page == Page::Install {
            self.tag("");
        }
        let n = self.tucks;
        let after = |wait, on| Task::perform(tokio::time::sleep(wait), move |_| Message::Tag(n, on));
        Task::batch([after(TAG_IN, true), after(TAG_OUT, false)])
    }

    /// 독에서 나온다. 고르기 전이었으면 바로 설치로
    fn open(&mut self) {
        if !std::mem::replace(&mut self.docked, false) {
            return;
        }
        self.been = true;
        self.tucks += 1;
        if self.page == Page::Choose {
            (self.page, self.slide) = (Page::Wifi, false);
        }
        self.tag("");
        client::send(Request::Show(LAYER.into()));
    }
}

fn keys(event: Event, _: iced::event::Status, _: iced::window::Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(key), .. }) => Some(Message::Pressed(key)),
        _ => None,
    }
}

fn events() -> impl Stream<Item = Message> {
    let (tx, rx) = mpsc::unbounded();
    let config = tx.clone();
    seon_config::watch(move |c| config.unbounded_send(Message::Config(c)).is_ok());
    client::run(vec![], move |event| match event {
        seon_ipc::Event::Setup(said) => tx.unbounded_send(Message::Said(said)).is_ok(),
        _ => true,
    });
    rx
}

fn news() -> impl Stream<Item = Message> {
    use iced::futures::StreamExt;
    let rx = NEWS.lock().unwrap().take();
    iced::futures::stream::iter(rx).flatten().map(Message::News)
}

/// 화면이 다 넘어가기를 기다리는 시간은 컴포지터의 것보다 짧아야 한다
const _: () = assert!(DARK.as_millis() > preset::SCENE.duration.as_millis());
