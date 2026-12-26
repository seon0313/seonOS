//! Bluetooth: BlueZ. 이미 짝지은 기기의 연결·해제만 한다 (새 기기 짝짓기는 시스템 설정에서).

use std::collections::HashSet;
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender as Sender;
use zbus::{fdo::PropertiesProxy, zvariant::OwnedObjectPath, zvariant::Value, Connection};

use super::{get, having, objects, Update};

#[derive(Clone, Debug, PartialEq)]
pub struct Bluetooth {
    pub on: bool,
    pub devices: Vec<Device>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub path: OwnedObjectPath,
    pub name: String,
    pub kind: Kind,
    pub connected: bool,
    /// 연결하거나 끊는 중
    pub busy: bool,
    /// 마지막 연결이 안 됐음
    pub failed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Headphones,
    Keyboard,
    Mouse,
    Other,
}

#[derive(Debug)]
pub enum Command {
    Power(bool),
    Connect(OwnedObjectPath, bool),
    /// (안에서만) 연결·해제가 끝남
    Done(OwnedObjectPath, bool),
}

pub struct Service {
    commands: Sender<Command>,
    busy: HashSet<OwnedObjectPath>,
    failed: Option<OwnedObjectPath>,
}

const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";

impl Service {
    pub fn new(commands: Sender<Command>) -> Self {
        Self { commands, busy: HashSet::new(), failed: None }
    }
}

impl super::Service for Service {
    const NAMES: &'static [&'static str] = &[BLUEZ];
    type State = Bluetooth;
    type Command = Command;

    async fn read(&mut self, bus: &Connection, running: bool) -> zbus::Result<Option<Bluetooth>> {
        if !running {
            return Ok(None);
        }
        let all = objects(bus, BLUEZ, "/").await?;
        let Some((adapter, properties)) = having(&all, ADAPTER).min_by_key(|(p, _)| p.as_str()) else { return Ok(None) };
        let devices = having(&all, DEVICE).filter(|(_, d)| get::<bool>(d, "Paired") == Some(true) && get::<OwnedObjectPath>(d, "Adapter").as_ref() == Some(adapter));
        let mut devices: Vec<Device> = devices
            .map(|(path, d)| Device {
                path: path.clone(),
                name: get(d, "Alias").or_else(|| get(d, "Name")).unwrap_or_default(),
                kind: match get::<String>(d, "Icon").unwrap_or_default().as_str() {
                    i if i.starts_with("audio-") => Kind::Headphones,
                    "input-keyboard" => Kind::Keyboard,
                    "input-mouse" | "input-tablet" => Kind::Mouse,
                    _ => Kind::Other,
                },
                connected: get(d, "Connected").unwrap_or(false),
                busy: self.busy.contains(path),
                failed: self.failed.as_ref() == Some(path),
            })
            .collect();
        devices.sort_by(|a, b| (!a.connected, &a.name).cmp(&(!b.connected, &b.name)));
        Ok(Some(Bluetooth { on: get(properties, "Powered").unwrap_or(false), devices }))
    }

    async fn run(&mut self, bus: &Connection, command: Command) -> zbus::Result<()> {
        match command {
            Command::Power(on) => {
                let all = objects(bus, BLUEZ, "/").await?;
                let Some((path, _)) = having(&all, ADAPTER).min_by_key(|(p, _)| p.as_str()) else { return Ok(()) };
                let adapter = PropertiesProxy::builder(bus).destination(BLUEZ)?.path(path)?.build().await?;
                adapter.set(ADAPTER.try_into()?, "Powered", Value::from(on)).await?;
            }
            Command::Connect(path, on) if !self.busy.contains(&path) => {
                self.busy.insert(path.clone());
                self.failed = None;
                // 몇 초씩 걸리므로 따로 기다린다
                let (bus, done) = (bus.clone(), self.commands.clone());
                tokio::spawn(async move {
                    let method = if on { "Connect" } else { "Disconnect" };
                    let call = bus.call_method(Some(BLUEZ), &path, Some(DEVICE), method, &());
                    let ok = matches!(tokio::time::timeout(Duration::from_secs(30), call).await, Ok(Ok(_)));
                    let _ = done.send(Command::Done(path, ok));
                });
            }
            Command::Connect(..) => {}
            Command::Done(path, ok) => {
                self.busy.remove(&path);
                self.failed = (!ok).then_some(path);
            }
        }
        Ok(())
    }

    fn update(state: Option<Bluetooth>) -> Update {
        Update::Bluetooth(state)
    }
}
