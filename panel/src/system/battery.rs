//! 배터리: UPower 가 여러 배터리를 합쳐 알려주는 값. UPower 가 없으면 /sys 를 30초마다 읽는다.

use std::time::Duration;

use zbus::{fdo::PropertiesProxy, Connection};

use super::{get, Update};

#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub charge: Charge,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Charge {
    /// 쓰는 중: 남은 시간 (분, 모르면 None)
    Using(Option<u32>),
    /// 충전 중: 다 찰 때까지
    Charging(Option<u32>),
    /// 전원은 꽂혔지만 충전하지 않음 (보호 충전 등)
    Plugged,
    Full,
}

impl Battery {
    pub fn charging(&self) -> bool {
        matches!(self.charge, Charge::Charging(_))
    }

    /// "4시간 14분 남음"
    pub fn label(&self) -> String {
        let time = |m: u32| if m >= 60 { format!("{}시간 {}분", m / 60, m % 60) } else { format!("{m}분") };
        match self.charge {
            Charge::Using(Some(m)) => format!("{} 남음", time(m)),
            Charge::Using(None) => "배터리 사용 중".into(),
            Charge::Charging(Some(m)) => format!("완충까지 {}", time(m)),
            Charge::Charging(None) => "충전 중".into(),
            Charge::Plugged => "전원 연결됨".into(),
            Charge::Full => "충전 완료".into(),
        }
    }
}

pub struct Service;

const UPOWER: &str = "org.freedesktop.UPower";

impl super::Service for Service {
    const NAMES: &'static [&'static str] = &[UPOWER];
    type State = Battery;
    type Command = ();

    async fn read(&mut self, bus: &Connection, running: bool) -> zbus::Result<Option<Battery>> {
        if !running {
            return Ok(from_sys());
        }
        let properties = PropertiesProxy::builder(bus).destination(UPOWER)?.path("/org/freedesktop/UPower/devices/DisplayDevice")?.build().await?;
        let device = properties.get_all("org.freedesktop.UPower.Device".try_into()?).await?;
        // 2 = 배터리 (3 = UPS 는 데스크탑)
        if !get::<bool>(&device, "IsPresent").unwrap_or(false) || get::<u32>(&device, "Type") != Some(2) {
            return Ok(None);
        }
        let minutes = |key| get::<i64>(&device, key).filter(|s| *s > 0).map(|s| (s as f64 / 60.0).round() as u32);
        let percent = get::<f64>(&device, "Percentage").unwrap_or(0.0).round().clamp(0.0, 100.0) as u8;
        let charge = match get::<u32>(&device, "State") {
            Some(1) => Charge::Charging(minutes("TimeToFull")),
            Some(4) => Charge::Full,
            Some(5) => Charge::Plugged,
            _ => Charge::Using(minutes("TimeToEmpty")),
        };
        Ok(Some(Battery { percent, charge }))
    }

    async fn run(&mut self, _: &Connection, _: ()) -> zbus::Result<()> {
        Ok(())
    }

    fn update(state: Option<Battery>) -> Update {
        Update::Battery(state.or_else(from_sys))
    }

    fn poll(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }
}

fn from_sys() -> Option<Battery> {
    let battery = std::fs::read_dir("/sys/class/power_supply").ok()?.flatten().map(|e| e.path()).find(|p| {
        let read = |f| std::fs::read_to_string(p.join(f)).unwrap_or_default();
        // scope = Device 는 마우스·키보드 배터리
        read("type").trim() == "Battery" && read("scope").trim() != "Device" && p.join("capacity").exists()
    })?;
    let read = |f| std::fs::read_to_string(battery.join(f)).unwrap_or_default();
    let charge = match read("status").trim() {
        "Charging" => Charge::Charging(None),
        "Full" => Charge::Full,
        "Not charging" => Charge::Plugged,
        _ => Charge::Using(None),
    };
    Some(Battery { percent: read("capacity").trim().parse::<u8>().ok()?.min(100), charge })
}

#[test]
fn labels() {
    let label = |charge| Battery { percent: 50, charge }.label();
    assert_eq!(label(Charge::Using(Some(254))), "4시간 14분 남음");
    assert_eq!(label(Charge::Using(Some(42))), "42분 남음");
    assert_eq!(label(Charge::Charging(Some(60))), "완충까지 1시간 0분");
}
