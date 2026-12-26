//! 화면 밝기와 소리 크기. 처음 한 번, 그리고 제어센터가 열려 있는 동안만 1초마다 읽는다.
//!
//!   밝기: /sys/class/backlight 를 읽고, 바꾸는 건 logind 에 부탁한다 (루트 권한이 필요 없다)
//!   소리: PipeWire 기본 출력. WirePlumber 의 wpctl 을 쓴다

use std::path::PathBuf;
use std::time::Duration;

use tokio::process::Command as Process;
use tokio::sync::mpsc::{UnboundedReceiver as Receiver, UnboundedSender as Sender};
use zbus::Connection;

use super::Update;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    /// 0..1
    pub volume: f32,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Command {
    /// 제어센터가 열림 / 닫힘
    Watch(bool),
    Brightness(f32),
    Volume(f32),
    Mute(bool),
}

pub async fn serve(mut commands: Receiver<Command>, out: Sender<Update>) {
    let (mut watching, mut bus) = (false, None);
    let mut last = (None, None);
    // 처음 열 때부터 자리가 있도록 한 번 읽어 둔다
    let _ = out.send(Update::Brightness(backlight().and_then(|b| b.read())));
    let _ = out.send(Update::Sound(sound().await));
    loop {
        let tick = async {
            if watching { tokio::time::sleep(Duration::from_secs(1)).await } else { std::future::pending().await }
        };
        let first = tokio::select! {
            command = commands.recv() => match command {
                Some(c) => Some(c),
                None => return,
            },
            _ = tick => None,
        };
        // 슬라이더를 끄는 동안은 명령이 쏟아진다: 쌓인 것 중 마지막 값만
        let (mut brightness, mut volume, mut mute, mut changed) = (None, None, None, first.is_some());
        for command in first.into_iter().chain(std::iter::from_fn(|| commands.try_recv().ok())) {
            match command {
                Command::Watch(on) => {
                    watching = on;
                    last = (None, None);
                    changed = false;
                }
                Command::Brightness(v) => brightness = Some(v),
                Command::Volume(v) => volume = Some(v),
                Command::Mute(on) => mute = Some(on),
            }
        }
        if let Some(v) = brightness {
            set_brightness(&mut bus, v).await;
        }
        if let Some(v) = volume {
            wpctl(&["set-volume", SINK, &format!("{v:.2}")]).await;
        }
        if let Some(on) = mute {
            wpctl(&["set-mute", SINK, if on { "1" } else { "0" }]).await;
        }
        // 방금 바꾼 값은 화면에 이미 있다. 다음 읽기에서 실제 값과 맞춘다
        if !watching || changed {
            last = (None, None);
            continue;
        }
        let now = (backlight().and_then(|b| b.read()), sound().await);
        if last != (Some(now.0), Some(now.1)) {
            last = (Some(now.0), Some(now.1));
            if out.send(Update::Brightness(now.0)).is_err() || out.send(Update::Sound(now.1)).is_err() {
                return;
            }
        }
    }
}

struct Backlight {
    path: PathBuf,
    max: u32,
}

/// 화면 밝기 장치. 여럿이면 firmware > platform > raw 순서 (커널 문서가 권하는 순서)
fn backlight() -> Option<Backlight> {
    let rank = |p: &PathBuf| match std::fs::read_to_string(p.join("type")).unwrap_or_default().trim() {
        "firmware" => 0,
        "platform" => 1,
        _ => 2,
    };
    let root = std::env::var_os("SEON_TEST_BACKLIGHT").map_or_else(|| "/sys/class/backlight".into(), PathBuf::from);
    let path = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).min_by_key(rank)?;
    let max = std::fs::read_to_string(path.join("max_brightness")).ok()?.trim().parse().ok().filter(|m| *m > 0)?;
    Some(Backlight { path, max })
}

impl Backlight {
    fn read(&self) -> Option<f32> {
        let now: u32 = std::fs::read_to_string(self.path.join("brightness")).ok()?.trim().parse().ok()?;
        Some((now as f32 / self.max as f32).clamp(0.0, 1.0))
    }
}

async fn set_brightness(bus: &mut Option<Connection>, value: f32) {
    let Some(light) = backlight() else { return };
    // 맨 아래로 내려도 화면이 완전히 꺼지지 않게
    let raw = ((value * light.max as f32).round() as u32).clamp((light.max / 100).max(1), light.max);
    let name = light.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if bus.is_none() {
        *bus = Connection::system().await.ok();
    }
    let Some(conn) = bus else { return };
    let (service, session, interface) = ("org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session");
    if let Err(e) = conn.call_method(Some(service), session, Some(interface), "SetBrightness", &("backlight", name, raw)).await {
        eprintln!("밝기를 못 바꿈: {e}");
        *bus = None;
    }
}

const SINK: &str = "@DEFAULT_AUDIO_SINK@";

async fn wpctl(args: &[&str]) -> Option<String> {
    let out = Process::new("wpctl").args(args).env("LC_ALL", "C").output().await.ok().filter(|o| o.status.success())?;
    String::from_utf8(out.stdout).ok()
}

async fn sound() -> Option<Sound> {
    parse(&wpctl(&["get-volume", SINK]).await?)
}

/// "Volume: 0.45 [MUTED]"
fn parse(line: &str) -> Option<Sound> {
    let volume = line.split_whitespace().nth(1)?.parse::<f32>().ok()?;
    Some(Sound { volume: volume.clamp(0.0, 1.0), muted: line.contains("[MUTED]") })
}

#[test]
fn volume_line() {
    assert_eq!(parse("Volume: 0.45\n"), Some(Sound { volume: 0.45, muted: false }));
    assert_eq!(parse("Volume: 1.20 [MUTED]\n"), Some(Sound { volume: 1.0, muted: true }));
    assert_eq!(parse(""), None);
}
