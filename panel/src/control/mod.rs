//! 제어센터: 상단바의 Wi-Fi·Bluetooth·배터리 알약을 누르면 열린다.
//!
//! 레이어 표면("seon-control")은 가장 긴 화면이 들어가게 넉넉하고, 실제 판 모양은 plate.rs 가 매번 컴포지터에 알린다.
//! 값을 바꾸면 화면이 먼저 바뀌고 실제 기기에는 system/ 이 전달한다. 안 됐으면 실제 값이 돌아와서 되돌아간다.
//!
//!   mod.rs   - 상태와 동작
//!   view.rs  - 그리기 (첫 화면, Wi-Fi 목록, Bluetooth 목록)
//!   plate.rs - 바탕 판
//!   kept.rs  - 화면에서 사라지는 중인 것들 (없어진 네트워크, 접히는 비밀번호 칸, 빠진 장치)
//!
//! 바뀌는 것은 모두 움직인다 (seon-ui 의 pages, rows, reveal, swap, gauge). 닫혀 있거나 바뀌는 게 없으면 그리지 않는다.

mod kept;
mod plate;
mod view;

use iced::{widget, window, Element, Task};
use iced_layershell::reexport::{Anchor, NewLayerShellSettings};
use seon_config::{program, Mode, Settings};
use zbus::zvariant::OwnedObjectPath;

use kept::Kept;

use crate::popup::Popup;
use crate::system::{self, bluetooth, levels, power, wifi, wifi::Link, System};

pub const LAYER: &str = "seon-control";
/// 화면 오른쪽 끝, 상단바와의 간격
const MARGIN: (i32, i32) = (4, 10);
/// 목록이 가장 길 때도 들어가는 높이
const HEIGHT: u32 = 560;

#[derive(Debug, Clone)]
pub enum Message {
    Page(Page),
    Wifi(bool),
    Bluetooth(bool),
    Mode,
    Blur,
    Brightness(f32),
    Volume(f32),
    Mute,
    Power(power::Mode),
    /// 네트워크를 누름
    Network(String),
    /// 비밀번호 입력
    Password(wifi::Secret),
    Join,
    /// 기기를 누름 → 연결하거나 끊기
    Device(OwnedObjectPath, bool),
    Open(App),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Main,
    Wifi,
    Bluetooth,
}

/// 제어센터에서 여는 앱
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Settings,
    Wifi,
    Bluetooth,
}

impl App {
    /// 설치돼 있는 첫 번째 것
    fn command(self) -> Option<std::process::Command> {
        let mut command = program::first(match self {
            App::Settings => &["seon-settings"],
            App::Wifi => &["gnome-control-center wifi", "nm-connection-editor"],
            App::Bluetooth => &["gnome-control-center bluetooth", "blueman-manager"],
        })?;
        if command.get_program().to_string_lossy().ends_with("gnome-control-center") {
            command.env("XDG_CURRENT_DESKTOP", "GNOME"); // 다른 데스크톱에서는 실행을 거절한다
        }
        Some(command)
    }
}

pub struct Control {
    popup: Popup,
    page: Page,
    /// 비밀번호를 묻는 중
    asking: Option<Asking>,
    /// 화면에 그릴 것 (사라지는 중인 것까지)
    kept: Kept,
    /// 자세한 설정 앱이 있나 (없으면 "설정…" 을 숨긴다)
    wifi_app: bool,
    bluetooth_app: bool,
}

#[derive(Clone)]
struct Asking {
    network: String,
    password: wifi::Secret,
    /// 방금 넣은 비밀번호로 연결하지 못했다
    wrong: bool,
}

fn field_id() -> widget::Id {
    widget::Id::new("wifi-password")
}

impl Control {
    pub fn open(system: &System) -> (Self, Task<crate::Message>) {
        let settings = NewLayerShellSettings {
            size: Some((seon_theme::control::WIDTH as u32, HEIGHT)),
            anchor: Anchor::Top | Anchor::Right,
            margin: Some((MARGIN.0, MARGIN.1, 0, 0)),
            ..Default::default()
        };
        let (popup, task) = Popup::open(LAYER, settings);
        system::levels(levels::Command::Watch(true));
        let (wifi_app, bluetooth_app) = (App::Wifi.command().is_some(), App::Bluetooth.command().is_some());
        (Self { popup, page: Page::Main, asking: None, kept: Kept::new(system), wifi_app, bluetooth_app }, task)
    }

    pub fn id(&self) -> window::Id {
        self.popup.id
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn is_gone(&self) -> bool {
        self.popup.is_gone()
    }

    pub fn close(&mut self) -> Task<crate::Message> {
        system::levels(levels::Command::Watch(false));
        system::wifi(wifi::Command::Browse(false));
        self.popup.close()
    }

    /// 닫히는 중에 다시 누름
    pub fn reopen(&mut self, system: &System) {
        self.page = Page::Main;
        self.asking = None;
        self.kept = Kept::new(system);
        system::levels(levels::Command::Watch(true));
        self.popup.reopen();
    }

    pub fn remove(self) -> Task<crate::Message> {
        self.popup.remove()
    }

    pub fn update(&mut self, msg: Message, system: &mut System, config: &mut Settings) -> Task<crate::Message> {
        let task = self.act(msg, system, config);
        self.kept.follow(system, self.page, self.asking.as_ref());
        task
    }

    fn act(&mut self, msg: Message, system: &mut System, config: &mut Settings) -> Task<crate::Message> {
        match msg {
            Message::Page(page) => {
                if page == Page::Wifi || self.page == Page::Wifi {
                    system::wifi(wifi::Command::Browse(page == Page::Wifi));
                }
                self.page = page;
                self.asking = None;
            }
            Message::Wifi(on) => {
                if let Some(w) = &mut system.wifi {
                    w.on = on;
                }
                self.asking = None;
                system::wifi(wifi::Command::Power(on));
            }
            Message::Bluetooth(on) => {
                if let Some(b) = &mut system.bluetooth {
                    b.on = on;
                }
                system::bluetooth(bluetooth::Command::Power(on));
            }
            Message::Mode => edit(config, |s| s.mode = if s.mode == Mode::Dark { Mode::Light } else { Mode::Dark }),
            Message::Blur => edit(config, |s| s.blur = !s.blur),
            Message::Brightness(v) => {
                system.brightness = Some(v);
                system::levels(levels::Command::Brightness(v));
            }
            Message::Volume(volume) => {
                // 크기를 움직이면 음소거가 풀린다
                if system.sound.is_some_and(|s| s.muted) {
                    system::levels(levels::Command::Mute(false));
                }
                system.sound = Some(levels::Sound { volume, muted: false });
                system::levels(levels::Command::Volume(volume));
            }
            Message::Mute => {
                if let Some(s) = &mut system.sound {
                    s.muted = !s.muted;
                    system::levels(levels::Command::Mute(s.muted));
                }
            }
            Message::Power(mode) => {
                if let Some(p) = &mut system.power {
                    p.active = Some(mode);
                }
                system::power(mode);
            }
            Message::Network(name) => return self.choose(name, system),
            Message::Password(password) => {
                if let Some(a) = &mut self.asking {
                    a.password = password;
                    a.wrong = false;
                }
            }
            Message::Join => {
                let enough = |a: &Asking| network(system, &a.network).is_some_and(|n| a.password.0.chars().count() >= n.security.min_password());
                if self.asking.as_ref().is_some_and(enough) {
                    let Asking { network, password, .. } = self.asking.take().unwrap();
                    connect(system, network, Some(password));
                }
            }
            Message::Device(path, on) => {
                let device = system.bluetooth.iter_mut().flat_map(|b| &mut b.devices).find(|d| d.path == path);
                if let Some(d) = device {
                    (d.busy, d.failed) = (true, false);
                }
                system::bluetooth(bluetooth::Command::Connect(path, on));
            }
            Message::Open(app) => {
                if let Some(command) = app.command() {
                    program::spawn(command);
                }
                return self.close();
            }
        }
        Task::none()
    }

    /// 네트워크를 누름: 저장돼 있거나 비밀번호가 없으면 바로 연결, 아니면 비밀번호를 묻는다
    fn choose(&mut self, name: String, system: &mut System) -> Task<crate::Message> {
        let Some(n) = network(system, &name) else { return Task::none() };
        if n.link != Link::None {
            return Task::none();
        }
        if self.asking.as_ref().is_some_and(|a| a.network == name) {
            self.asking = None; // 다시 누르면 접기
        } else if n.security == wifi::Security::Other && !n.saved {
            // 회사·학교 계정 방식은 여기서 못 묻는다
            return if self.wifi_app { self.act(Message::Open(App::Wifi), system, &mut Settings::load()) } else { Task::none() };
        } else if n.security.locked() && !n.saved {
            return self.ask(name, false);
        } else {
            self.asking = None;
            connect(system, name, None);
        }
        Task::none()
    }

    fn ask(&mut self, network: String, wrong: bool) -> Task<crate::Message> {
        self.asking = Some(Asking { network, password: Default::default(), wrong });
        widget::operation::focus(field_id())
    }

    /// 기기 상태가 새로 왔을 때
    pub fn system_changed(&mut self, before: Option<&wifi::Wifi>, system: &System) -> Task<crate::Message> {
        let task = self.ask_again(before, system);
        self.kept.follow(system, self.page, self.asking.as_ref());
        task
    }

    /// 비밀번호가 틀려 연결하지 못했으면 다시 묻는다
    fn ask_again(&mut self, before: Option<&wifi::Wifi>, system: &System) -> Task<crate::Message> {
        let failed = system.wifi.as_ref().and_then(|w| w.failed.clone());
        if self.page != Page::Wifi || failed.is_none() || failed == before.and_then(|w| w.failed.clone()) {
            return Task::none();
        }
        let name = failed.unwrap();
        match network(system, &name).filter(|n| n.link == Link::None).map(|n| n.security) {
            Some(wifi::Security::Psk | wifi::Security::Sae) if self.asking.is_none() => self.ask(name, true),
            _ => Task::none(),
        }
    }

    pub fn view<'a>(&'a self, system: &'a System, config: &'a Settings) -> Element<'a, crate::Message> {
        view::view(self, system, config).map(crate::Message::Control)
    }
}

fn network<'a>(system: &'a System, name: &str) -> Option<&'a wifi::Network> {
    system.wifi.as_ref()?.networks.iter().find(|n| n.name == name)
}

fn connect(system: &mut System, name: String, password: Option<wifi::Secret>) {
    if let Some(w) = &mut system.wifi {
        w.failed = None;
        for n in w.networks.iter_mut().filter(|n| n.name == name) {
            n.link = Link::Connecting;
        }
    }
    system::wifi(wifi::Command::Connect(name, password));
}

/// 화면에 바로 반영하고 저장 (컴포지터·독·설정 앱은 파일을 보고 따라온다)
fn edit(config: &mut Settings, change: impl Fn(&mut Settings)) {
    match Settings::edit(&change) {
        Ok(new) => *config = new,
        Err(e) => {
            eprintln!("설정 저장 실패: {e}");
            change(config);
        }
    }
}
