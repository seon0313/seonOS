//! 상단 패널: 왼쪽 = 로고, 앱 이름, 앱 메뉴 / 오른쪽 = 상태 표시. 각 요소는 modules/ 의 모듈.
//! 로고(logo_menu.rs)나 앱 메뉴를 누르면 dropdown.rs 가 그 아래에 메뉴를, 상태 알약을 누르면 control/ 이 제어센터를 띄운다.
//! 재시동·종료·로그아웃 전에는 ask.rs 가 확인 창을 띄운다.
//! 실제 기기 상태(Wi-Fi, 배터리 …)는 system/ 이 읽는다.
//!
//! 바뀐 게 있을 때만 깨어난다: 설정 파일, 컴포지터, 기기 신호, 분이 바뀔 때.

mod ask;
mod control;
mod dropdown;
mod logo_menu;
mod menus;
mod modules;
mod plate;
mod popup;
mod system;
mod ui;

use std::time::{Duration, Instant};

use ask::{Ask, Question};
use control::Control;
use iced::futures::{channel::mpsc, stream, Stream, StreamExt};
use iced::widget::{column, container, row, rule, Row, Space};
use dropdown::{Dropdown, Entry, Owner};
use iced::{keyboard, window, Alignment, Element, Event, Length, Subscription, Task, Theme};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings};
use iced_layershell::to_layer_message;
use logo_menu::Choice;
use modules::Module;
use seon_anim::preset;
use seon_apps::Picture;
use seon_config::{program, Settings as Config};
use seon_ipc::{Curtain, Focus, MenuAddress, Request};
use seon_ui::Look;
use system::{session::{self, End, Trouble}, System};
use ui::Fx;

pub const HEIGHT: u32 = 32;

/// 모든 모듈이 같은 메시지를 받고, 필요한 것만 처리한다
#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    /// 분이 바뀜
    Minute,
    /// 설정 파일이 바뀜
    Config(Config),
    /// 기기 상태가 바뀜
    System(system::Update),
    /// 애니메이션 중일 때 매 프레임 (다시 그리기용)
    Frame,
    /// 포커스된 앱이 바뀜 (컴포지터가 알려줌)
    Focus(Focus),
    /// 앱 메뉴를 D-Bus 로 읽어옴: (어느 앱의 메뉴인지, 최상위 항목)
    MenuLoaded(Focus, Vec<menus::Top>),
    /// 최상위 항목을 누름: (몇 번째, 항목 왼쪽 x)
    MenuClicked(usize, f32),
    /// 펼칠 내용을 읽어옴
    MenuOpened(usize, f32, MenuAddress, Vec<menus::Entry>),
    MenuActivate(MenuAddress, menus::Action),
    /// 메뉴에서 고르는 줄이 바뀜 (마우스)
    MenuPick(Option<usize>),
    /// 메뉴의 줄을 누름
    MenuChoose(usize),
    /// 로고를 누름: (왼쪽 x)
    LogoClicked(f32),
    /// 로고 메뉴에서 고름
    Choice(Choice),
    /// 열려 있는 창들의 app_id
    Windows(Vec<String>),
    /// 확인 창을 띄울 준비가 됨: (물을 것, 열려 있는 앱)
    Ask(Question, Vec<Picture>),
    /// 묻는 사이에 열려 있는 앱이 바뀜
    AskApps(Vec<Picture>),
    /// 확인 창에 답함
    Answer(bool),
    /// 잠자기에서 깨어났거나, 재시동·종료를 못 함
    Ended(End, Result<(), Trouble>),
    /// 메뉴나 확인 창에서 누른 키
    Key(window::Id, keyboard::key::Named),
    /// 상태 알약을 누름
    ControlToggle,
    Control(control::Message),
    /// 메뉴나 제어센터가 포커스를 잃음
    Dismiss(window::Id),
    /// Esc: 메뉴와 제어센터는 닫고, 확인 창은 취소
    Escape(window::Id),
    /// 메뉴나 제어센터가 다 사라짐
    PopupGone(window::Id),
}

/// 모듈 + 내용이 마지막으로 바뀐 시각 (페이드 시작점)
struct Slot {
    module: Box<dyn Module>,
    last: String,
    changed: Instant,
}

struct Panel {
    left: Vec<Slot>,
    /// Wi-Fi·Bluetooth·배터리 (한 알약, 누르면 제어센터)
    status: Vec<Slot>,
    right: Vec<Slot>,
    config: Config,
    system: System,
    dropdown: Option<Dropdown>,
    control: Option<Control>,
    ask: Option<Ask>,
    /// 열려 있는 창들의 app_id
    windows: Vec<String>,
    /// 잠자기·재시동·종료·로그아웃으로 넘어가는 중
    ending: bool,
}

impl Panel {
    fn slots(&mut self) -> impl Iterator<Item = &mut Slot> {
        self.left.iter_mut().chain(&mut self.status).chain(&mut self.right)
    }
}

fn main() -> Result<(), iced_layershell::Error> {
    let slots = |mods: Vec<Box<dyn Module>>| mods.into_iter().map(|module| Slot { module, last: String::new(), changed: Instant::now() }).collect();

    let mut app = iced_layershell::daemon(
        move || {
            let config = Config::load();
            seon_ui::motion::set_enabled(config.animations);
            Panel { left: slots(modules::left()), status: slots(modules::status()), right: slots(modules::right()), config, system: System::default(), dropdown: None, control: None, ask: None, windows: vec![], ending: false }
        },
        || "seon-panel".into(),
        update,
        view,
    )
    .theme(|panel: &Panel, _| seon_ui::theme(panel.config.mode))
    // 지우기 색은 투명으로: 반투명 재질은 위젯으로 칠해야 컴포지터가 기대하는 premultiplied 알파가 된다
    .style(|panel, _| iced::theme::Style { background_color: iced::Color::TRANSPARENT, text_color: panel.config.palette().on_surface.into() })
    .subscription(subscription)
    .settings(Settings {
        layer_settings: LayerShellSettings {
            anchor: Anchor::Top | Anchor::Left | Anchor::Right,
            layer: Layer::Top,
            size: Some((0, HEIGHT)),
            exclusive_zone: HEIGHT as i32,
            keyboard_interactivity: KeyboardInteractivity::None,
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

fn update(panel: &mut Panel, msg: Message) -> Task<Message> {
    // 메뉴와 제어센터, 설정은 여기서, 나머지는 모듈로
    let mut task = Task::none();
    match msg {
        // 펼쳐진 항목을 다시 누르면 닫기
        Message::MenuClicked(i, _) if panel.dropdown.as_ref().is_some_and(|d| d.is_open() && d.owner == Owner::App(i)) => return close_menu(panel),
        Message::MenuOpened(i, x, addr, entries) => {
            let entries = entries.into_iter().map(|e| match e {
                menus::Entry::Item(label, keys, action) => Entry::Item(label, keys, action.map(|a| Message::MenuActivate(addr.clone(), a).into())),
                menus::Entry::Separator => Entry::Separator,
            });
            // 메뉴 글자가 항목 글자와 줄이 맞게 조금 왼쪽으로
            return open_menu(panel, Owner::App(i), x - 6.0, entries.collect());
        }
        Message::MenuActivate(addr, action) => return Task::future(menus::activate(addr, action)).discard(),
        Message::LogoClicked(x) => {
            return match &mut panel.dropdown {
                Some(d) if d.owner == Owner::Logo && d.is_open() => d.close(),
                Some(d) if d.owner == Owner::Logo => {
                    d.reopen();
                    Task::none()
                }
                _ => open_menu(panel, Owner::Logo, x, logo_menu::items()),
            };
        }
        Message::MenuPick(line) => {
            if let Some(d) = &mut panel.dropdown {
                d.pick(line);
            }
            return Task::none();
        }
        Message::MenuChoose(line) => return panel.dropdown.as_mut().map_or(Task::none(), |d| d.choose(line)),
        Message::Key(id, key) => {
            return match (&mut panel.dropdown, &mut panel.ask) {
                (Some(d), _) if d.id() == id => d.key(key),
                (_, Some(a)) if a.id() == id => a.key(key),
                _ => Task::none(),
            };
        }
        Message::Choice(choice) => return choose(panel, choice),
        Message::Windows(windows) => {
            panel.windows = windows;
            if panel.ask.as_ref().is_some_and(Ask::is_open) {
                return Task::perform(ask::pictures(panel.windows.clone(), panel.config.scale as f32), Message::AskApps);
            }
            return Task::none();
        }
        Message::Ask(question, apps) => return open_ask(panel, question, apps),
        Message::AskApps(apps) => {
            if let Some(a) = &mut panel.ask {
                a.set_apps(apps);
            }
            return Task::none();
        }
        Message::Answer(yes) => {
            let Some(ask) = &mut panel.ask else { return Task::none() };
            let agreed = ask.agreed().filter(|_| yes);
            let close = if agreed.is_some() { ask.close() } else { take_back(ask) };
            let wait = if seon_ui::motion::enabled() { preset::CLOSE.duration } else { Duration::ZERO };
            return match agreed {
                None | Some(Question::Failed(..)) => close,
                Some(Question::LogOut) => {
                    panel.ending = true;
                    let leave = async move {
                        tokio::time::sleep(wait).await;
                        seon_ipc::client::send(Request::Curtain(Curtain::LogOut));
                    };
                    Task::batch([close, Task::future(leave).discard()])
                }
                Some(Question::End(end)) => Task::batch([close, finish(panel, end, wait)]),
            };
        }
        Message::Ended(end, result) => {
            panel.ending = false;
            return result.map_or_else(|trouble| open_ask(panel, Question::Failed(end, trouble), vec![]), |_| Task::none());
        }
        Message::ControlToggle => {
            return match &mut panel.control {
                Some(c) if c.is_open() => c.close(),
                Some(c) => {
                    c.reopen(&panel.system);
                    Task::none()
                }
                None => {
                    let (control, open) = Control::open(&panel.system);
                    panel.control = Some(control);
                    Task::batch([close_menu(panel), open])
                }
            };
        }
        Message::Control(msg) => {
            let Some(control) = &mut panel.control else { return Task::none() };
            task = control.update(msg, &mut panel.system, &mut panel.config);
            seon_ui::motion::set_mode(panel.config.mode);
            // 알약의 아이콘도 바로 따라오게
            return Task::batch([task, notify(panel, &Message::Frame)]);
        }
        Message::Escape(id) if panel.ask.as_ref().is_some_and(|a| a.id() == id) => return take_back(panel.ask.as_mut().unwrap()),
        Message::Dismiss(id) | Message::Escape(id) => {
            return match (&panel.dropdown, &panel.control) {
                (Some(d), _) if d.id() == id => close_menu(panel),
                (_, Some(c)) if c.id() == id => close_control(panel),
                _ => Task::none(),
            };
        }
        Message::PopupGone(id) => {
            if panel.dropdown.as_ref().is_some_and(|d| d.id() == id && d.is_gone()) {
                return panel.dropdown.take().unwrap().remove();
            }
            if panel.control.as_ref().is_some_and(|c| c.id() == id && c.is_gone()) {
                return panel.control.take().unwrap().remove();
            }
            if panel.ask.as_ref().is_some_and(|a| a.id() == id && a.is_gone()) {
                return panel.ask.take().unwrap().remove();
            }
            return Task::none();
        }
        Message::Config(config) => {
            seon_ui::motion::set_enabled(config.animations);
            seon_ui::motion::set_mode(config.mode);
            panel.config = config;
            return Task::none();
        }
        Message::System(ref update) => {
            let before = panel.system.wifi.clone();
            panel.system.apply(update.clone());
            if let Some(control) = &mut panel.control {
                task = control.system_changed(before.as_ref(), &panel.system);
            }
        }
        _ => {}
    }
    Task::batch([task, notify(panel, &msg)])
}

/// 모든 모듈에 알리고, 내용이 바뀐 모듈은 다시 페이드인
fn notify(panel: &mut Panel, msg: &Message) -> Task<Message> {
    let now = Instant::now();
    let system = panel.system.clone();
    let tasks = panel.slots().map(|slot| {
        slot.module.system(&system);
        let task = slot.module.update(msg);
        let state = format!("{:?}", slot.module);
        if state != slot.last {
            if slot.module.fades() || slot.last.is_empty() {
                slot.changed = now;
            }
            slot.last = state;
        }
        task
    });
    Task::batch(tasks.collect::<Vec<_>>())
}

/// 메뉴를 펼친다. 다른 메뉴로 옮겨 갈 때는 사라지는 움직임 없이 바로 바꾼다
fn open_menu(panel: &mut Panel, owner: Owner, left: f32, entries: Vec<Entry>) -> Task<Message> {
    let old = panel.dropdown.take().map_or(Task::none(), Dropdown::remove);
    let (dropdown, open) = Dropdown::open(owner, left, entries);
    panel.dropdown = Some(dropdown);
    Task::batch([old, close_control(panel), open])
}

/// 로고 메뉴에서 고른 뒤 메뉴가 사라지기 시작하고 나서 시작한다
fn choose(panel: &mut Panel, choice: Choice) -> Task<Message> {
    let wait = if seon_ui::motion::enabled() { preset::ms(90) } else { Duration::ZERO };
    let settings = |command: &'static str| {
        let open = async move {
            tokio::time::sleep(wait).await;
            if let Some(command) = program::first(&[command]) {
                program::spawn(command);
            }
        };
        Task::future(open).discard()
    };
    match choice {
        Choice::About => settings("seon-settings about"),
        Choice::Settings => settings("seon-settings"),
        Choice::Sleep => finish(panel, End::Sleep, wait),
        Choice::Ask(question) => prepare(panel, question, wait),
    }
}

/// 확인 창을 띄울 준비. 다 되면 `Message::Ask`
fn prepare(panel: &Panel, question: Question, wait: Duration) -> Task<Message> {
    let ready = ask::prepare(question, panel.windows.clone(), panel.config.scale as f32, wait);
    Task::perform(ready, |(question, apps)| Message::Ask(question, apps))
}

fn open_ask(panel: &mut Panel, question: Question, apps: Vec<Picture>) -> Task<Message> {
    if panel.ending {
        return Task::none();
    }
    if question == Question::LogOut {
        seon_ipc::client::send(Request::MayLogOut(true));
    }
    match &mut panel.ask {
        // 이미 묻고 있다
        Some(a) if a.is_open() => Task::none(),
        Some(a) => {
            a.reopen(question, apps);
            Task::none()
        }
        None => {
            let (ask, open) = Ask::open(question, apps);
            panel.ask = Some(ask);
            Task::batch([close_menu(panel), close_control(panel), open])
        }
    }
}

/// 안 하기로 했다
fn take_back(ask: &mut Ask) -> Task<Message> {
    if ask.is_open() {
        seon_ipc::client::send(Request::MayLogOut(false));
    }
    ask.close()
}

/// 잠자기, 재시동, 종료. 결과는 `Message::Ended`
fn finish(panel: &mut Panel, end: End, wait: Duration) -> Task<Message> {
    if std::mem::replace(&mut panel.ending, true) {
        return Task::none();
    }
    let run = async move {
        tokio::time::sleep(wait).await;
        session::run(end).await
    };
    Task::perform(run, move |result| Message::Ended(end, result))
}

fn close_menu(panel: &mut Panel) -> Task<Message> {
    panel.dropdown.as_mut().map_or(Task::none(), Dropdown::close)
}

fn close_control(panel: &mut Panel) -> Task<Message> {
    panel.control.as_mut().map_or(Task::none(), Control::close)
}

fn view(panel: &Panel, id: window::Id) -> Element<'_, Message, Theme> {
    if let Some(a) = panel.ask.as_ref().filter(|a| a.id() == id) {
        return a.view(panel.config.blur);
    }
    match (&panel.dropdown, &panel.control) {
        (Some(d), _) if d.id() == id => d.view(),
        (_, Some(c)) if c.id() == id => c.view(&panel.system, &panel.config),
        _ => bar(panel),
    }
}

fn bar(panel: &Panel) -> Element<'_, Message, Theme> {
    let bar = row![
        side(panel, &panel.left),
        Space::new().width(Length::Fill),
        ui::status(side(panel, &panel.status), panel.control.as_ref().is_some_and(Control::is_open)).on_press(Message::ControlToggle),
        side(panel, &panel.right)
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    // 아래쪽 얇은 선 (`.panel` 의 border-bottom)
    let line = rule::horizontal(1).style(|t| rule::Style {
        color: seon_ui::color(seon_ui::palette(t).hairline),
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    });
    let bar = container(column![container(bar).padding([0, 10]).height(Length::Fill).align_y(Alignment::Center), line]).height(Length::Fill);
    // 블러가 켜져 있으면 재질(반투명), 아니면 거의 불투명 (뒤는 컴포지터가 흐리게 처리)
    seon_ui::surface(bar, |p, s| Look::new(seon_ui::color(p.material_solid.mix(p.material, s.on)), seon_ui::color(p.on_surface)))
        .selected(panel.config.blur)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn side<'a>(panel: &Panel, slots: &'a [Slot]) -> Row<'a, Message> {
    let now = Instant::now();
    let animations = panel.config.animations;
    let open_menu = panel.dropdown.as_ref().filter(|d| d.is_open()).map(|d| d.owner);
    let palette = seon_ui::palette(&seon_ui::theme(panel.config.mode));
    let fx = move |s: &Slot| Fx { changed: s.changed, now, enabled: animations, palette, open_menu };
    let items = slots.iter().filter_map(move |s| s.module.view(&fx(s)));
    row(items).spacing(2).align_y(Alignment::Center)
}

fn subscription(panel: &Panel) -> Subscription<Message> {
    let now = Instant::now();
    let fading = panel.config.animations && panel.left.iter().chain(&panel.status).chain(&panel.right).any(|s| Fx::animating(s.changed, now));
    // 상단바의 글자와 아이콘은 색을 정해서 만든다 → 색 모드가 넘어가는 동안 다시 만든다
    let animating = fading || seon_ui::motion::mode_busy(now) || seon_ui::motion::mode_busy(now - Duration::from_millis(50));
    Subscription::batch([
        Subscription::run(events),
        if animating { iced::time::every(Duration::from_millis(16)).map(|_| Message::Frame) } else { Subscription::none() },
        iced::event::listen_with(keys),
    ])
}

/// 메뉴나 제어센터가 포커스를 잃거나 Esc 를 누르면 닫기. 메뉴와 확인 창은 키보드로도 고른다
fn keys(event: Event, _: iced::event::Status, id: window::Id) -> Option<Message> {
    use keyboard::key::Named;
    match event {
        Event::Window(window::Event::Unfocused) => Some(Message::Dismiss(id)),
        Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(key), .. }) => match key {
            Named::Escape => Some(Message::Escape(id)),
            Named::ArrowUp | Named::ArrowDown | Named::ArrowLeft | Named::ArrowRight | Named::Home | Named::End | Named::Enter | Named::Space | Named::Tab => {
                Some(Message::Key(id, key))
            }
            _ => None,
        },
        _ => None,
    }
}

/// 바깥에서 오는 소식 전부: 설정 파일, 컴포지터(포커스, 창 목록, 로그아웃 단축키), 기기, 시계
fn events() -> impl Stream<Item = Message> {
    let (tx, rx) = mpsc::unbounded();
    let config = tx.clone();
    seon_config::watch(move |c| config.unbounded_send(Message::Config(c)).is_ok());
    // 접속하면 "앱 메뉴는 패널이 띄움"을 알려서, 앱이 창 안 메뉴바를 숨기게 한다
    seon_ipc::client::run(vec![seon_ipc::Request::ShowsMenu], move |event| {
        // 메뉴 시험용: SEON_TEST_FOCUS 에 포커스 줄을 넣으면 그 앱이 포커스된 것처럼 (examples/fake_menu.rs)
        let test = std::env::var("SEON_TEST_FOCUS").ok().and_then(|l| Focus::from_line(&l.replace("\\t", "\t")));
        match event {
            seon_ipc::Event::Focus(focus) => tx.unbounded_send(Message::Focus(test.unwrap_or(focus))).is_ok(),
            seon_ipc::Event::Windows(windows) => tx.unbounded_send(Message::Windows(windows)).is_ok(),
            seon_ipc::Event::LogOut => tx.unbounded_send(Message::Choice(Choice::Ask(Question::LogOut))).is_ok(),
            _ => true,
        }
    });
    stream::select_all([rx.boxed(), system::updates().map(Message::System).boxed(), minutes().boxed()])
}

/// 분이 바뀔 때마다. 잠자기에서 깨어나도 늦지 않게 10초마다 시계를 확인한다 (바뀌지 않았으면 조용히)
fn minutes() -> impl Stream<Item = Message> {
    stream::unfold(modules::minute_now(), |last| async move {
        loop {
            let now = chrono::Local::now();
            let left = 60_000 - (now.timestamp_millis().rem_euclid(60_000) as u64);
            tokio::time::sleep(Duration::from_millis((left + 5).min(10_000))).await;
            let minute = modules::minute_now();
            if minute != last {
                return Some((Message::Minute, minute));
            }
        }
    })
}
