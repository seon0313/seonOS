//! **가짜 실행부.** 화면을 보고 눌러 보기 위한 것으로, 이 컴퓨터의 아무것도 읽거나 바꾸지 않는다.
//!
//! 디스크와 네트워크 목록은 아래에 적힌 그대로이고, 설치는 9초 동안 숫자를 올리는 것이 전부다.
//! 파일을 열거나 명령을 실행하는 코드가 없다. 받은 비밀번호는 글자 수만 보고 버린다.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::futures::channel::mpsc::UnboundedSender;
use seon_anim::Curve;

use super::{Disk, Engine, Kind, Network, News, Order, Part, Phase, Way, GB};

/// 이 환경 변수가 있으면 첫 설치가 도중에 실패한다. 다시 시도하면 된다 (실패 화면을 보려고)
const FAIL: &str = "SEONOS_SETUP_FAIL";
const FAIL_AT: f32 = 57.0;

const LENGTH: Duration = Duration::from_secs(9);
/// 화면이 넘어가는 동안 기다렸다가 시작
const WAIT: Duration = Duration::from_millis(420);
const TICK: Duration = Duration::from_millis(50);
/// Wi-Fi 에 연결하는 척하는 시간
const JOIN: Duration = Duration::from_millis(900);

pub struct Fake {
    news: UnboundedSender<News>,
    fail: bool,
    running: Arc<AtomicBool>,
}

impl Fake {
    pub fn new(news: UnboundedSender<News>) -> Self {
        Self { news, fail: std::env::var_os(FAIL).is_some(), running: Default::default() }
    }

    fn say(&self, news: News) {
        let _ = self.news.unbounded_send(news);
    }
}

impl Engine for Fake {
    fn order(&mut self, order: Order) {
        match order {
            Order::Networks => self.say(News::Networks(networks())),
            Order::Disks => self.say(News::Disks(disks())),
            Order::Join(name, password) => {
                let locked = networks().iter().any(|n| n.name == name && n.locked);
                let good = !locked || password.reveal().chars().count() >= 8;
                let tx = self.news.clone();
                std::thread::spawn(move || {
                    if locked {
                        std::thread::sleep(JOIN);
                    }
                    let _ = tx.unbounded_send(if good { News::Joined(name) } else { News::NotJoined });
                });
            }
            Order::Install(plan) => {
                if self.running.swap(true, Ordering::Relaxed) {
                    return;
                }
                let fail = std::mem::take(&mut self.fail);
                let (tx, running, erased) = (self.news.clone(), self.running.clone(), plan.way == Way::Erase);
                std::thread::spawn(move || {
                    pretend(&tx, fail, erased);
                    running.store(false, Ordering::Relaxed);
                });
            }
            // 컴포지터가 화면만 넘긴다
            Order::Restart | Order::Off => {}
        }
    }
}

/// 설치하는 척
fn pretend(tx: &UnboundedSender<News>, fail: bool, erased: bool) {
    std::thread::sleep(WAIT);
    let start = Instant::now();
    loop {
        let x = (start.elapsed().as_secs_f64() / LENGTH.as_secs_f64()).min(1.0);
        let percent = percent(x);
        let failed = fail && percent >= FAIL_AT;
        let percent = if failed { FAIL_AT } else { percent };
        if tx.unbounded_send(News::Progress { percent, phase: phase(percent) }).is_err() {
            return;
        }
        if failed {
            for line in ["copy  57%  usr/lib64/libLLVM.so", "I/O error, dev nvme0n1, sector 412876032", "write failed: Input/output error (5)"] {
                let _ = tx.unbounded_send(News::Log(line.into()));
            }
            let _ = tx.unbounded_send(News::Failed { erased });
            return;
        }
        if x >= 1.0 {
            let _ = tx.unbounded_send(News::Done);
            return;
        }
        std::thread::sleep(TICK);
    }
}

/// 지난 시간(0~1) → 퍼센트. 파일을 복사하는 동안이 가장 길다
fn percent(x: f64) -> f32 {
    let p = match x {
        x if x < 0.08 => x / 0.08 * 4.0,
        x if x < 0.8 => {
            let t = (x - 0.08) / 0.72;
            4.0 + 78.0 * (0.9 * t + 0.1 * Curve::Standard.apply(t))
        }
        x if x < 0.92 => 82.0 + 12.0 * (x - 0.8) / 0.12,
        x => 94.0 + 6.0 * (x - 0.92) / 0.08,
    };
    p as f32
}

fn phase(percent: f32) -> Phase {
    match percent {
        p if p < 4.0 => Phase::Disk,
        p if p < 82.0 => Phase::Files,
        p if p < 94.0 => Phase::Boot,
        _ => Phase::Settings,
    }
}

fn networks() -> Vec<Network> {
    let n = |name: &str, level, locked| Network { name: name.into(), level, locked };
    vec![n("우리집 5G", 3, true), n("우리집", 3, true), n("카페 2층", 2, true), n("공개 Wi-Fi", 1, false)]
}

pub fn disks() -> Vec<Disk> {
    let p = |name: &str, bytes, kind| Part { name: name.into(), bytes, kind };
    let first = vec![p("시작 영역", 3 * GB / 10, Kind::System), p("Windows", 598 * GB, Kind::Windows), p("복구 영역", GB, Kind::System), p("빈 공간", 401 * GB, Kind::Free)];
    let d = |id: &str, name: &str, bus: &str, gb, parts, usable| Disk { id: id.into(), name: name.into(), bus: bus.into(), bytes: gb * GB, parts, usable };
    vec![
        d("fake-1", "내장 디스크 1", "NVMe", 1000, first, true),
        d("fake-2", "내장 디스크 2", "SATA", 500, vec![p("자료", 500 * GB, Kind::Data)], true),
        d("fake-usb", "설치 USB", "", 32, vec![], false),
    ]
}

#[test]
fn climbs_to_the_end() {
    let steps: Vec<f32> = (0..=100).map(|i| percent(i as f64 / 100.0)).collect();
    assert_eq!((steps[0], steps[100]), (0.0, 100.0));
    assert!(steps.windows(2).all(|w| w[0] < w[1] && w[1] - w[0] < 3.0), "{steps:?}");
    assert_eq!([0.0, 50.0, 90.0, 99.0].map(phase), [Phase::Disk, Phase::Files, Phase::Boot, Phase::Settings]);
}
