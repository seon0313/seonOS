//! 전원 모드 (절약 · 균형 · 성능). power-profiles-daemon 또는 tuned-ppd 가 같은 이름으로 제공한다.
//! 기기가 지원하는 모드만 보여준다.

use std::collections::HashMap;

use zbus::{fdo::PropertiesProxy, zvariant::OwnedValue, zvariant::Value, Connection};

use super::{get, Update};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Saver,
    Balanced,
    Performance,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Saver, Mode::Balanced, Mode::Performance];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Saver => "절약",
            Mode::Balanced => "균형",
            Mode::Performance => "성능",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Mode::Saver => "power-saver",
            Mode::Balanced => "balanced",
            Mode::Performance => "performance",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }
}

pub type Command = Mode;

#[derive(Clone, Debug, PartialEq)]
pub struct Power {
    pub active: Option<Mode>,
    pub modes: Vec<Mode>,
}

pub struct Service;

/// 새 이름 먼저, 예전 이름 다음. (버스 이름 = 인터페이스 이름, 경로)
const APIS: [(&str, &str); 2] = [
    ("org.freedesktop.UPower.PowerProfiles", "/org/freedesktop/UPower/PowerProfiles"),
    ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
];

/// 있는 쪽 (꺼져 있으면 이때 켜진다)
async fn properties(bus: &Connection) -> zbus::Result<Option<(&'static str, PropertiesProxy<'static>, HashMap<String, OwnedValue>)>> {
    for (name, path) in APIS {
        let proxy = PropertiesProxy::builder(bus).destination(name)?.path(path)?.build().await?;
        if let Ok(all) = proxy.get_all(name.try_into()?).await {
            return Ok(Some((name, proxy, all)));
        }
    }
    Ok(None)
}

impl super::Service for Service {
    const NAMES: &'static [&'static str] = &[APIS[0].0, APIS[1].0];
    type State = Power;
    type Command = Command;

    async fn read(&mut self, bus: &Connection, _: bool) -> zbus::Result<Option<Power>> {
        let Some((_, _, all)) = properties(bus).await? else { return Ok(None) };
        let ids: Vec<HashMap<String, OwnedValue>> = get(&all, "Profiles").unwrap_or_default();
        let ids: Vec<String> = ids.iter().filter_map(|p| get(p, "Profile")).collect();
        let modes: Vec<Mode> = Mode::ALL.into_iter().filter(|m| ids.iter().any(|id| id == m.id())).collect();
        let active = get::<String>(&all, "ActiveProfile").and_then(|id| Mode::from_id(&id));
        Ok((modes.len() > 1).then_some(Power { active, modes }))
    }

    async fn run(&mut self, bus: &Connection, mode: Mode) -> zbus::Result<()> {
        let Some((name, proxy, _)) = properties(bus).await? else { return Ok(()) };
        Ok(proxy.set(name.try_into()?, "ActiveProfile", Value::from(mode.id())).await?)
    }

    fn update(state: Option<Power>) -> Update {
        Update::Power(state)
    }
}
