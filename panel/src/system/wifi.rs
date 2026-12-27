//! Wi-Fi: NetworkManager. 켜고 끄기, 주변 네트워크 목록, 연결 (저장된 것, 열린 것, 비밀번호가 필요한 것).
//!
//! 비밀번호는 `Secret` 에 담겨 D-Bus 로만 전달된다: 로그(Debug)에는 가려지고, 명령줄이나 파일에는 쓰지 않는다.
//! 저장은 NetworkManager 가 한다. 새 네트워크에 실패하면 방금 만든 연결을 지워서 틀린 비밀번호가 남지 않게 한다.

use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use zbus::{
    fdo::PropertiesProxy,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
    Connection,
};

use super::{get, having, interface, objects, Objects, Properties, Update};

#[derive(Clone, Debug, PartialEq)]
pub struct Wifi {
    pub on: bool,
    pub networks: Vec<Network>,
    /// 마지막으로 연결하지 못한 네트워크
    pub failed: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub name: String,
    /// 막대 0~3
    pub level: u8,
    pub security: Security,
    pub saved: bool,
    pub link: Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    None,
    Connecting,
    Connected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    Open,
    /// WPA2 이하 / WPA3
    Psk,
    Sae,
    /// 회사·학교 계정(802.1X), WEP: 여기서는 연결할 수 없고 시스템 설정으로
    Other,
}

impl Security {
    pub fn locked(self) -> bool {
        self != Security::Open
    }

    /// 비밀번호가 이만큼은 돼야 한다
    pub fn min_password(self) -> usize {
        if self == Security::Psk { 8 } else { 1 }
    }
}

impl Wifi {
    pub fn connected(&self) -> Option<&Network> {
        self.networks.iter().find(|n| n.link == Link::Connected)
    }
}

/// 비밀번호. 출력하면 가려진다
#[derive(Clone, Default, PartialEq)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("(비밀번호)")
    }
}

#[derive(Debug)]
pub enum Command {
    Power(bool),
    Connect(String, Option<Secret>),
    /// 네트워크 목록을 보는 중인가 (보는 동안 주변을 다시 찾는다)
    Browse(bool),
}

#[derive(Default)]
pub struct Service {
    browsing: bool,
    /// 저장된 연결 → 네트워크 이름 (Wi-Fi 가 아니면 None)
    saved: HashMap<OwnedObjectPath, Option<String>>,
    trying: Option<Trying>,
    failed: Option<String>,
}

/// 연결하는 중
struct Trying {
    name: String,
    /// NetworkManager 의 활성 연결
    active: OwnedObjectPath,
    /// 이번에 새로 만든 연결 (실패하면 지운다)
    created: Option<OwnedObjectPath>,
}

const NM: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const ACCESS_POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const PROFILE: &str = "org.freedesktop.NetworkManager.Settings.Connection";

type Settings<V> = HashMap<String, HashMap<String, V>>;

/// 주변의 신호 하나
struct AccessPoint {
    path: OwnedObjectPath,
    name: String,
    strength: u8,
    security: Security,
}

impl super::Service for Service {
    const NAMES: &'static [&'static str] = &[NM];
    type State = Wifi;
    type Command = Command;

    async fn read(&mut self, bus: &Connection, running: bool) -> zbus::Result<Option<Wifi>> {
        if !running {
            return Ok(None);
        }
        let all = objects(bus, NM, "/org/freedesktop").await?;
        let Some((device, _)) = device(&all) else { return Ok(None) };
        self.read_saved(bus, &all).await;
        self.check_attempt(bus, &all).await;

        let manager = interface(&all, NM_PATH, NM);
        let flag = |key| manager.and_then(|m| get::<bool>(m, key)).unwrap_or(false);
        let on = flag("WirelessEnabled") && flag("WirelessHardwareEnabled");

        // 지금 붙어 있는 (또는 붙는 중인) 네트워크
        let active = interface(&all, device, DEVICE).and_then(|d| get::<OwnedObjectPath>(d, "ActiveConnection"));
        let active = active.and_then(|a| interface(&all, &a, ACTIVE));
        let link = active.and_then(|a| {
            let profile: OwnedObjectPath = get(a, "Connection")?;
            let name = self.saved.get(&profile)?.clone()?;
            Some((name, if get::<u32>(a, "State") == Some(2) { Link::Connected } else { Link::Connecting }))
        });

        let mut networks: Vec<Network> = vec![];
        for ap in access_points(&all, device).into_iter().filter(|_| on) {
            // 신호 여럿이 같은 이름이면 한 줄 (가장 센 것이 먼저 온다)
            if networks.iter().any(|n| n.name == ap.name) {
                continue;
            }
            let link = match (&link, &self.trying) {
                (Some((name, link)), _) if *name == ap.name => *link,
                (_, Some(t)) if t.name == ap.name => Link::Connecting,
                _ => Link::None,
            };
            networks.push(Network {
                level: bars(ap.strength),
                security: ap.security,
                saved: self.saved.values().any(|n| n.as_ref() == Some(&ap.name)),
                name: ap.name,
                link,
            });
        }
        networks.sort_by(|a, b| {
            let key = |n: &Network| (n.link != Link::Connected, !n.saved, 3 - n.level);
            key(a).cmp(&key(b)).then_with(|| a.name.cmp(&b.name))
        });
        Ok(Some(Wifi { on, networks, failed: self.failed.clone() }))
    }

    async fn run(&mut self, bus: &Connection, command: Command) -> zbus::Result<()> {
        match command {
            Command::Power(on) => {
                let manager = PropertiesProxy::builder(bus).destination(NM)?.path(NM_PATH)?.build().await?;
                Ok(manager.set(NM.try_into()?, "WirelessEnabled", Value::from(on)).await?)
            }
            Command::Browse(on) => {
                self.browsing = on;
                if on {
                    self.failed = None;
                    self.scan(bus).await;
                }
                Ok(())
            }
            Command::Connect(name, password) => {
                self.failed = None;
                let result = self.connect(bus, &name, password).await;
                if result.is_err() {
                    self.failed = Some(name);
                }
                result
            }
        }
    }

    fn update(state: Option<Wifi>) -> Update {
        Update::Wifi(state)
    }

    fn poll(&self) -> Option<Duration> {
        self.browsing.then_some(Duration::from_secs(12))
    }
}

impl Service {
    /// 주변 다시 찾기. 너무 자주 부르면 NetworkManager 가 거절하는데, 그건 괜찮다
    async fn scan(&self, bus: &Connection) {
        let Ok(all) = objects(bus, NM, "/org/freedesktop").await else { return };
        if let Some((device, _)) = device(&all) {
            let options = HashMap::<&str, Value>::new();
            let _ = bus.call_method(Some(NM), device, Some(WIRELESS), "RequestScan", &(options,)).await;
        }
    }

    /// 저장된 연결의 네트워크 이름을 읽어 둔다 (처음 보는 것만)
    async fn read_saved(&mut self, bus: &Connection, all: &Objects) {
        let now: Vec<&OwnedObjectPath> = having(all, PROFILE).map(|(p, _)| p).collect();
        self.saved.retain(|p, _| now.contains(&p));
        for path in now {
            if !self.saved.contains_key(path) {
                let name = profile(bus, path).await.ok().and_then(|s| {
                    let ssid: Vec<u8> = get(s.get("802-11-wireless")?, "ssid")?;
                    Some(String::from_utf8_lossy(&ssid).into_owned())
                });
                self.saved.insert(path.clone(), name);
            }
        }
    }

    /// 연결 시도가 끝났는지
    async fn check_attempt(&mut self, bus: &Connection, all: &Objects) {
        let Some(trying) = &self.trying else { return };
        match interface(all, &trying.active, ACTIVE).and_then(|a| get::<u32>(a, "State")) {
            Some(0 | 1) => return, // 아직
            Some(2) => {}          // 됐다
            _ => {
                let Trying { name, created, .. } = self.trying.take().unwrap();
                if let Some(profile) = created {
                    forget(bus, &profile).await;
                    self.saved.remove(&profile);
                }
                self.failed = Some(name);
                return;
            }
        }
        self.trying = None;
    }

    async fn connect(&mut self, bus: &Connection, name: &str, password: Option<Secret>) -> zbus::Result<()> {
        // 앞서 시도하던 것이 있으면 그만둔다
        if let Some(Trying { created: Some(profile), .. }) = self.trying.take() {
            forget(bus, &profile).await;
        }
        let all = objects(bus, NM, "/org/freedesktop").await?;
        let Some((device, _)) = device(&all) else { return Ok(()) };
        let Some(ap) = access_points(&all, device).into_iter().find(|ap| ap.name == name) else {
            return Err(zbus::Error::Failure("네트워크를 찾을 수 없습니다.".into()));
        };
        let saved = self.saved.iter().find(|(_, n)| n.as_deref() == Some(name)).map(|(p, _)| p.clone());
        let (created, active) = match saved {
            Some(saved) => {
                if let Some(password) = password {
                    change_password(bus, &saved, ap.security, password).await?;
                }
                let reply = bus.call_method(Some(NM), NM_PATH, Some(NM), "ActivateConnection", &(&saved, device, &ap.path)).await?;
                (None, reply.body().deserialize::<OwnedObjectPath>()?)
            }
            None => {
                let text = |s: &str| Value::from(s.to_owned());
                let mut settings: Settings<Value> = HashMap::from([
                    ("connection".into(), HashMap::from([("id".into(), text(name)), ("type".into(), text("802-11-wireless"))])),
                    ("802-11-wireless".into(), HashMap::from([("ssid".into(), Value::from(name.as_bytes().to_vec())), ("mode".into(), text("infrastructure"))])),
                ]);
                if let Some(password) = password {
                    settings.insert("802-11-wireless-security".into(), secret(ap.security, password));
                }
                let reply = bus.call_method(Some(NM), NM_PATH, Some(NM), "AddAndActivateConnection", &(settings, device, &ap.path)).await?;
                let (profile, active) = reply.body().deserialize::<(OwnedObjectPath, OwnedObjectPath)>()?;
                (Some(profile), active)
            }
        };
        self.trying = Some(Trying { name: name.into(), active, created });
        Ok(())
    }
}

/// Wi-Fi 장치 (여럿이면 가장 쓸 만한 상태인 것)
fn device(all: &Objects) -> Option<(&OwnedObjectPath, &Properties)> {
    having(all, WIRELESS).max_by_key(|(path, _)| interface(all, path, DEVICE).and_then(|d| get::<u32>(d, "State")).unwrap_or(0))
}

/// 주변 신호, 센 것부터 (이름을 숨긴 것은 뺀다)
fn access_points(all: &Objects, device: &OwnedObjectPath) -> Vec<AccessPoint> {
    let paths: Vec<OwnedObjectPath> = interface(all, device, WIRELESS).and_then(|w| get(w, "AccessPoints")).unwrap_or_default();
    let mut found: Vec<AccessPoint> = paths
        .into_iter()
        .filter_map(|path| {
            let p = interface(all, &path, ACCESS_POINT)?;
            let ssid: Vec<u8> = get(p, "Ssid")?;
            let name = String::from_utf8_lossy(&ssid).into_owned();
            let number = |key| get::<u32>(p, key).unwrap_or(0);
            let security = security(number("Flags"), number("WpaFlags") | number("RsnFlags"));
            (!name.trim_matches('\0').is_empty()).then_some(AccessPoint { path, name, strength: get(p, "Strength").unwrap_or(0), security })
        })
        .collect();
    found.sort_by_key(|ap| std::cmp::Reverse(ap.strength));
    found
}

/// NM80211ApFlags 와 NM80211ApSecurityFlags 에서
fn security(flags: u32, keys: u32) -> Security {
    const PRIVACY: u32 = 0x1;
    const PSK: u32 = 0x100;
    const ENTERPRISE: u32 = 0x200 | 0x2000;
    const SAE: u32 = 0x400;
    if keys & PSK != 0 {
        Security::Psk // WPA2/WPA3 겸용도 여기 (NetworkManager 가 알아서 WPA3 로 올린다)
    } else if keys & SAE != 0 {
        Security::Sae
    } else if keys & ENTERPRISE != 0 || (keys == 0 && flags & PRIVACY != 0) {
        Security::Other
    } else {
        Security::Open
    }
}

/// 신호 세기 0~100 → 막대 0~3
fn bars(strength: u8) -> u8 {
    match strength {
        60.. => 3,
        35.. => 2,
        10.. => 1,
        _ => 0,
    }
}

fn secret(security: Security, password: Secret) -> HashMap<String, Value<'static>> {
    let kind = if security == Security::Sae { "sae" } else { "wpa-psk" };
    HashMap::from([("key-mgmt".into(), Value::from(kind)), ("psk".into(), Value::from(password.0))])
}

/// 저장된 연결의 설정 (비밀번호는 들어 있지 않다)
async fn profile(bus: &Connection, path: &OwnedObjectPath) -> zbus::Result<Settings<OwnedValue>> {
    bus.call_method(Some(NM), path, Some(PROFILE), "GetSettings", &()).await?.body().deserialize()
}

/// 저장된 연결 지우기 (이번에 만든 것에만 쓴다)
async fn forget(bus: &Connection, path: &OwnedObjectPath) {
    let _ = bus.call_method(Some(NM), path, Some(PROFILE), "Delete", &()).await;
}

/// 저장된 네트워크의 비밀번호가 바뀌었을 때: 나머지 설정은 그대로 두고 비밀번호만
async fn change_password(bus: &Connection, path: &OwnedObjectPath, security: Security, password: Secret) -> zbus::Result<()> {
    let old = profile(bus, path).await?;
    let mut settings: Settings<Value> = old.into_iter().map(|(k, v)| (k, v.into_iter().map(|(k, v)| (k, v.into())).collect())).collect();
    settings.entry("802-11-wireless-security".into()).or_default().extend(secret(security, password));
    bus.call_method(Some(NM), path, Some(PROFILE), "Update", &(settings,)).await?;
    Ok(())
}

#[test]
fn password_never_prints() {
    let command = Command::Connect("집".into(), Some(Secret("hunter22".into())));
    assert!(!format!("{command:?}").contains("hunter22"));
}

#[test]
fn security_flags() {
    assert_eq!(security(0, 0), Security::Open);
    assert_eq!(security(1, 0x188), Security::Psk);
    assert_eq!(security(1, 0x588), Security::Psk);
    assert_eq!(security(1, 0x488), Security::Sae);
    assert_eq!(security(1, 0x288), Security::Other);
    assert_eq!(security(1, 0), Security::Other);
    assert_eq!(security(0, 0x888), Security::Open); // OWE: 비밀번호 없는 암호화
}
