//! 화면에 그릴 것을 실제 상태보다 조금 더 들고 있는다: 사라진 것도 사라지는 동안은 내용이 있어야 그릴 수 있다.

use seon_ui::rows;

use super::{Asking, Page};
use crate::system::{battery::Battery, bluetooth::Device, levels::Sound, power::Power, wifi, wifi::Network, System};

#[derive(Default)]
pub struct Kept {
    pub networks: rows::Kept<Network>,
    pub devices: rows::Kept<Device>,
    /// 지금 화면이 보여주는 것
    pub wifi: List,
    pub bluetooth: List,
    /// 비밀번호 칸들: 펴진 것 (또는 마지막으로 폈던 것), 그 전 것
    pub asked: Vec<Asking>,
    page: Page,

    pub brightness: Option<f32>,
    pub sound: Option<Sound>,
    pub battery: Option<Battery>,
    pub power: Option<Power>,
}

/// 목록 화면의 몸통
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum List {
    #[default]
    Off,
    /// 켜져 있지만 아직 아무것도 없음
    Empty,
    Rows,
}

impl List {
    fn of(on: Option<bool>, empty: bool) -> Self {
        match (on, empty) {
            (Some(true), false) => List::Rows,
            (Some(true), true) => List::Empty,
            _ => List::Off,
        }
    }
}

/// 목록이 보이는 중이면 줄 하나하나 맞추고, 막 보이기 시작했으면 통째로. 안 보이게 되면 마지막 모습 그대로 둔다
fn follow<T: Clone>(kept: &mut rows::Kept<T>, before: List, now: List, new: &[T], same: impl Fn(&T, &T) -> bool) {
    match (before, now) {
        (List::Rows, List::Rows) => kept.sync(new, same),
        (_, List::Rows) => kept.reset(new),
        _ => {}
    }
}

impl Kept {
    pub fn new(system: &System) -> Self {
        let mut kept = Self::default();
        kept.follow(system, Page::Main, None);
        kept
    }

    pub fn follow(&mut self, system: &System, page: Page, asking: Option<&Asking>) {
        // 다른 화면에서 막 넘어왔으면 목록은 처음 모습부터
        if std::mem::replace(&mut self.page, page) != page && page != Page::Main {
            (self.wifi, self.bluetooth) = (List::Off, List::Off);
        }
        let networks = system.wifi.as_ref().map_or(&[][..], |w| &w.networks);
        let list = List::of(system.wifi.as_ref().map(|w| w.on), networks.is_empty());
        follow(&mut self.networks, self.wifi, list, networks, |a, b| a.name == b.name);
        self.wifi = list;

        let devices = system.bluetooth.as_ref().map_or(&[][..], |b| &b.devices);
        let list = List::of(system.bluetooth.as_ref().map(|b| b.on), devices.is_empty());
        follow(&mut self.devices, self.bluetooth, list, devices, |a, b| a.path == b.path);
        self.bluetooth = list;

        // 접히는 칸에는 글자 수만 남긴다 (비밀번호는 들고 있지 않는다)
        for a in &mut self.asked {
            a.password = wifi::Secret("•".repeat(a.password.0.chars().count()));
        }
        if let Some(a) = asking {
            self.asked.retain(|old| old.network != a.network);
            self.asked.insert(0, a.clone());
            self.asked.truncate(2);
        }

        self.brightness = system.brightness.or(self.brightness);
        self.sound = system.sound.or(self.sound);
        self.battery = system.battery.clone().or(self.battery.take());
        self.power = system.power.clone().or(self.power.take());
    }
}
