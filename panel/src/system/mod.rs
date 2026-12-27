//! 실제 기기 상태 (제어센터와 상단바 알약이 보여주는 것). 기기 하나 = 파일 하나.
//!
//!   wifi.rs      - NetworkManager
//!   bluetooth.rs - BlueZ
//!   battery.rs   - UPower (없으면 /sys/class/power_supply)
//!   power.rs     - 전원 모드 (power-profiles-daemon)
//!   levels.rs    - 화면 밝기 (logind), 소리 (PipeWire)
//!   session.rs   - 잠자기, 재시동, 종료 (logind)
//!
//! D-Bus 기기는 `Service` 하나로 만들고 `serve` 가 돌린다: 신호가 오거나 명령을 처리하면 상태를 다시 읽고,
//! 달라졌을 때만 화면에 알린다. 기기나 서비스가 없으면 `None` → 화면에서 숨기거나 흐리게 한다.

pub mod battery;
pub mod bluetooth;
pub mod levels;
pub mod power;
pub mod session;
pub mod wifi;

use std::collections::HashMap;
use std::future::Future;
use std::sync::OnceLock;
use std::time::Duration;

use iced::futures::{stream, FutureExt, Stream, StreamExt};
use tokio::sync::mpsc::{unbounded_channel as channel, UnboundedReceiver as Receiver, UnboundedSender as Sender};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{fdo, names::OwnedInterfaceName, Connection, MatchRule, MessageStream};

#[derive(Clone, Debug, Default)]
pub struct System {
    pub wifi: Option<wifi::Wifi>,
    pub bluetooth: Option<bluetooth::Bluetooth>,
    pub battery: Option<battery::Battery>,
    pub power: Option<power::Power>,
    /// 0..1
    pub brightness: Option<f32>,
    pub sound: Option<levels::Sound>,
}

/// 새로 읽은 상태
#[derive(Clone, Debug)]
pub enum Update {
    Wifi(Option<wifi::Wifi>),
    Bluetooth(Option<bluetooth::Bluetooth>),
    Battery(Option<battery::Battery>),
    Power(Option<power::Power>),
    Brightness(Option<f32>),
    Sound(Option<levels::Sound>),
}

impl System {
    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Wifi(v) => self.wifi = v,
            Update::Bluetooth(v) => self.bluetooth = v,
            Update::Battery(v) => self.battery = v,
            Update::Power(v) => self.power = v,
            Update::Brightness(v) => self.brightness = v,
            Update::Sound(v) => self.sound = v,
        }
    }
}

struct Commands {
    wifi: Sender<wifi::Command>,
    bluetooth: Sender<bluetooth::Command>,
    power: Sender<power::Command>,
    levels: Sender<levels::Command>,
}

static COMMANDS: OnceLock<Commands> = OnceLock::new();

pub fn wifi(command: wifi::Command) {
    let _ = COMMANDS.get().map(|c| c.wifi.send(command));
}
pub fn bluetooth(command: bluetooth::Command) {
    let _ = COMMANDS.get().map(|c| c.bluetooth.send(command));
}
pub fn power(mode: power::Mode) {
    let _ = COMMANDS.get().map(|c| c.power.send(mode));
}
pub fn levels(command: levels::Command) {
    let _ = COMMANDS.get().map(|c| c.levels.send(command));
}

/// 모든 기기를 지켜보기 시작한다. 바뀔 때마다 `Update` (한 번만 부를 것)
pub fn updates() -> impl Stream<Item = Update> {
    let (out, updates) = channel();
    let ((wifi, a), (bluetooth, b), (power, c), (levels, d), (_, e)) = (channel(), channel(), channel(), channel(), channel());
    let again = bluetooth.clone();
    if COMMANDS.set(Commands { wifi, bluetooth, power, levels }).is_ok() {
        tokio::spawn(serve(wifi::Service::default(), a, out.clone()));
        tokio::spawn(serve(bluetooth::Service::new(again), b, out.clone()));
        tokio::spawn(serve(power::Service, c, out.clone()));
        tokio::spawn(serve(battery::Service, e, out.clone()));
        tokio::spawn(levels::serve(d, out));
    }
    stream::unfold(updates, |mut rx| async move { Some((rx.recv().await?, rx)) })
}

/// D-Bus 기기 하나
trait Service: Send + 'static {
    /// 버스 이름 (여러 개면 어느 것이든)
    const NAMES: &'static [&'static str];
    type State: Clone + PartialEq + Send;
    type Command: Send;

    /// 지금 상태. `running` = 서비스가 떠 있나. 기기가 없으면 None
    fn read(&mut self, bus: &Connection, running: bool) -> impl Future<Output = zbus::Result<Option<Self::State>>> + Send;
    fn run(&mut self, bus: &Connection, command: Self::Command) -> impl Future<Output = zbus::Result<()>> + Send;
    fn update(state: Option<Self::State>) -> Update;
    /// 신호가 없어도 이만큼 뒤에 다시 읽기
    fn poll(&self) -> Option<Duration> {
        None
    }
}

async fn serve<S: Service>(mut service: S, mut commands: Receiver<S::Command>, out: Sender<Update>) {
    loop {
        if let Err(e) = session(&mut service, &mut commands, &out).await {
            eprintln!("{}: {e}", S::NAMES[0]);
        }
        // 시스템 버스가 없거나 끊김
        if out.send(S::update(None)).is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
}

/// 신호가 몰려 올 때 (Wi-Fi 찾는 중 등) 이만큼 모아서 한 번에
const SETTLE: Duration = Duration::from_millis(120);

async fn session<S: Service>(service: &mut S, commands: &mut Receiver<S::Command>, out: &Sender<Update>) -> zbus::Result<()> {
    let bus = Connection::system().await?;
    let mut signals = stream::SelectAll::new();
    for name in S::NAMES {
        let from_service = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(*name)?.build();
        let comes_and_goes = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .add_arg(*name)?
            .build();
        for rule in [from_service, comes_and_goes] {
            signals.push(MessageStream::for_match_rule(rule, &bus, Some(256)).await?);
        }
    }
    let names = fdo::DBusProxy::new(&bus).await?;
    let mut last = None;
    loop {
        let mut running = false;
        for name in S::NAMES {
            running |= names.name_has_owner((*name).try_into()?).await?;
        }
        let state = service.read(&bus, running).await.unwrap_or_else(|e| {
            eprintln!("{}: {e}", S::NAMES[0]);
            None
        });
        if last.as_ref() != Some(&state) {
            if out.send(S::update(state.clone())).is_err() {
                return Ok(());
            }
            last = Some(state);
        }
        let poll = async {
            match service.poll() {
                Some(after) => tokio::time::sleep(after).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            signal = signals.next() => {
                if signal.is_none() {
                    return Err(zbus::Error::InputOutput(std::sync::Arc::new(std::io::ErrorKind::BrokenPipe.into())));
                }
                tokio::time::sleep(SETTLE).await;
                while let Some(Some(_)) = signals.next().now_or_never() {}
            }
            Some(command) = commands.recv() => {
                if let Err(e) = service.run(&bus, command).await {
                    eprintln!("{}: {e}", S::NAMES[0]);
                }
                last = None; // 화면은 먼저 바뀌어 있으니, 안 됐더라도 실제 상태를 꼭 다시 알려준다
            }
            _ = poll => {}
        }
    }
}

type Properties = HashMap<String, OwnedValue>;
type Objects = HashMap<OwnedObjectPath, HashMap<OwnedInterfaceName, Properties>>;

/// 서비스가 내보낸 물건 전부와 그 속성
async fn objects(bus: &Connection, service: &'static str, path: &'static str) -> zbus::Result<Objects> {
    let manager = fdo::ObjectManagerProxy::builder(bus).destination(service)?.path(path)?.build().await?;
    Ok(manager.get_managed_objects().await?)
}

/// path 의 interface 속성들
fn interface<'a>(objects: &'a Objects, path: &str, interface: &str) -> Option<&'a Properties> {
    objects.iter().find(|(p, _)| p.as_str() == path)?.1.iter().find(|(i, _)| i.as_str() == interface).map(|(_, p)| p)
}

/// 그 interface 를 가진 모든 물건
fn having<'a>(objects: &'a Objects, interface: &'a str) -> impl Iterator<Item = (&'a OwnedObjectPath, &'a Properties)> {
    objects.iter().filter_map(move |(path, all)| all.iter().find(|(i, _)| i.as_str() == interface).map(|(_, p)| (path, p)))
}

fn get<T: TryFrom<OwnedValue>>(properties: &Properties, key: &str) -> Option<T> {
    properties.get(key)?.try_clone().ok()?.try_into().ok()
}
