//! 설치 앱과 말하기. 한 줄에 말 하나, 필드는 탭 (약속: setup/src/engine/external.rs 의 머리말).
//!
//! 설치하는 동안에도 다른 말을 듣지만 하는 일은 한 번에 하나다. 화면이 먼저 끝나면 하던 설치를 마치고 끝낸다.

use std::collections::HashMap;
use std::io::{BufRead, Write};

use crate::{disks, networks, run, sh, Disk, How, News, Part, Plan, Refused, Step};

pub fn serve() -> Result<(), String> {
    // 화면이 끝나도 쓰다가 죽지 않게
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    // 화면에 보여 준 디스크. 설치할 때 그대로인지 본다
    let mut shown: Vec<Disk> = vec![];
    let mut fields: HashMap<String, String> = HashMap::new();
    let mut told = false;
    for line in std::io::stdin().lock().lines() {
        let mut line = line.map_err(|e| e.to_string())?;
        let words: Vec<&str> = line.split('\t').collect();
        match words[..] {
            ["networks"] => {
                let list = networks::list();
                for n in &list {
                    say(&["network", &n.name, &n.level.to_string(), if n.locked { "1" } else { "0" }]);
                }
                say(&["networks-end"]);
                // 랜선은 고르지 않아도 이미 이어져 있다. 나중에 무선을 고를 수 있으니 한 번만 말한다
                let wired = list.first().is_some_and(|n| n.name == networks::WIRED);
                if wired && !told {
                    say(&["joined", networks::WIRED]);
                }
                told = wired;
            }
            ["join", name, password] => match networks::join(name, password) {
                Ok(()) => say(&["joined", name]),
                Err(e) => {
                    say(&["log", &e]);
                    say(&["not-joined"]);
                }
            },
            ["disks"] => {
                shown = disks::list().unwrap_or_else(|e| {
                    say(&["log", &e]);
                    vec![]
                });
                show(&shown);
            }
            ["set", key, value] => {
                fields.insert(key.into(), value.into());
            }
            ["install"] => match plan(std::mem::take(&mut fields), &shown) {
                Ok(plan) => install(&plan),
                Err(e) => {
                    say(&["log", &e]);
                    say(&["failed", "0"]);
                }
            },
            ["restart"] => power("reboot"),
            ["off"] => power("poweroff"),
            _ => {}
        }
        // Safety: 0 은 올바른 UTF-8. 비밀번호가 들어 있었을 수 있다
        crate::wipe(unsafe { line.as_bytes_mut() });
    }
    Ok(())
}

fn say(fields: &[&str]) {
    let line = fields.iter().map(|f| f.replace(['\t', '\n', '\r'], " ")).collect::<Vec<_>>().join("\t");
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|_| out.flush());
}

fn power(how: &str) {
    if let Err(e) = sh::read("systemctl", &[how]) {
        say(&["log", &e]);
    }
}

fn install(plan: &Plan) {
    let mut step = Step::Disk;
    let mut shown = -1.0;
    run::run(plan, &mut |news| match news {
        News::Step(s) => step = s,
        News::Progress(p) => {
            let percent = (p * 1000.0).floor() / 10.0;
            // 설치가 끝났다는 말은 Done 이 한다
            if percent > shown {
                shown = percent;
                say(&["progress", &format!("{percent:.1}"), word(step)]);
            }
        }
        News::Log(text) => text.lines().for_each(|l| say(&["log", l])),
        News::Done(_) => say(&["done"]),
        News::Failed(f) => say(&["failed", if f.touched { "1" } else { "0" }]),
    });
}

fn word(step: Step) -> &'static str {
    match step {
        Step::Disk => "disk",
        Step::Files => "files",
        Step::Boot => "boot",
        Step::Settings => "settings",
    }
}

fn plan(mut fields: HashMap<String, String>, shown: &[Disk]) -> Result<Plan, String> {
    let mut take = |key: &str| fields.remove(key).ok_or(format!("설정이 빠졌다: {key}"));
    let disk = take("disk")?;
    let id = shown.iter().find(|d| d.path == disk).ok_or("보여 준 적 없는 디스크")?.id.clone();
    let how = match take("way")?.as_str() {
        "erase" => How::Erase,
        "free" => How::Free,
        w => return Err(format!("모르는 설치 방법: {w}")),
    };
    // 값에 줄바꿈이 없으므로(한 줄에 하나) 다른 설정을 끼워 넣을 수 없다. 나머지는 seon-config 의 기본값
    let mut settings = String::new();
    for key in ["mode", "wallpaper", "scale", "buttons"] {
        settings += &format!("{key} = {}\n", take(key)?);
    }
    Ok(Plan { disk, id, how, name: take("name")?, user: take("user")?, password: take("password")?, host: take("host")?, timezone: take("timezone")?, settings })
}

// ── 디스크를 화면의 말로 ───────────────────────────────────────

fn show(disks: &[Disk]) {
    let (mut inside, mut outside) = (0, 0);
    for d in disks {
        let n = if d.removable { &mut outside } else { &mut inside };
        *n += 1;
        let name = match d.refused {
            Some(Refused::InstallMedia) => "설치 USB".into(),
            _ if d.removable => format!("외장 디스크 {n}"),
            _ => format!("내장 디스크 {n}"),
        };
        say(&["disk", &d.path, &name, &d.bus, &d.size.to_string(), if d.refused.is_none() { "1" } else { "0" }]);
        for (name, size, kind) in parts(d) {
            say(&["part", &d.path, &name, &size.to_string(), kind]);
        }
    }
    say(&["disks-end"]);
}

/// 파티션과 그 사이의 빈 공간, 앞에서부터. 옆에 설치할 수 없는 디스크의 빈 공간은 적지 않는다 (고를 수 있는 것처럼 보인다)
fn parts(d: &Disk) -> Vec<(String, u64, &'static str)> {
    let mut out: Vec<(u64, String, u64, &str)> = d.parts.iter().map(|p| (p.start, title(d, p), p.size, kind(d, p))).collect();
    if d.free.is_some() {
        // 정렬하느라 남는 틈은 빼고
        out.extend(disks::gaps(d.size, 512, &d.parts).into_iter().filter(|g| g.1 >= 100 * disks::MIB).map(|(at, size)| (at, "빈 공간".into(), size, "free")));
    }
    out.sort_by_key(|p| p.0);
    out.into_iter().map(|(_, name, size, kind)| (name, size, kind)).collect()
}

fn kind(d: &Disk, p: &Part) -> &'static str {
    match p.kind.as_str() {
        _ if p.efi || p.system => "system",
        "ntfs" | "BitLocker" if d.systems.iter().any(|s| s == "Windows") && p.size >= 10_000_000_000 => "windows",
        _ if p.size < 2_000_000_000 => "system",
        _ if p.label == "seonOS" => "seonos",
        _ => "data",
    }
}

fn title(d: &Disk, p: &Part) -> String {
    match kind(d, p) {
        "windows" => "Windows".into(),
        "seonos" => "seonOS".into(),
        "system" if p.efi => "시작 영역".into(),
        "system" => "복구 영역".into(),
        _ if !p.label.is_empty() => p.label.clone(),
        _ => match p.kind.as_str() {
            "ext4" | "btrfs" | "xfs" | "crypto_LUKS" | "LVM2_member" => "Linux".into(),
            "apfs" => "macOS".into(),
            _ => "자료".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: u64 = 1_000_000_000;

    fn windows() -> Disk {
        let part = |start, size, kind: &str, efi, system| Part { path: String::new(), start, size, label: String::new(), kind: kind.into(), efi, system };
        Disk {
            path: "/dev/nvme0n1".into(),
            id: "id".into(),
            name: "Samsung".into(),
            bus: "NVMe".into(),
            size: 500 * G,
            removable: false,
            table: "gpt".into(),
            parts: vec![part(1 << 20, G / 10, "vfat", true, false), part(G, 400 * G, "ntfs", false, false), part(401 * G, G, "ntfs", false, true)],
            systems: vec!["Windows".into()],
            free: Some(97 * G),
            refused: None,
        }
    }

    #[test]
    fn in_order() {
        let names: Vec<_> = parts(&windows()).into_iter().map(|p| (p.0, p.2)).collect();
        let want = [("시작 영역", "system"), ("빈 공간", "free"), ("Windows", "windows"), ("복구 영역", "system"), ("빈 공간", "free")];
        assert_eq!(names, want.map(|(a, b)| (a.to_owned(), b)));
        // 옆에 설치할 수 없으면 빈 공간을 말하지 않는다
        assert!(parts(&Disk { free: None, ..windows() }).iter().all(|p| p.2 != "free"));
    }

    #[test]
    fn plans() {
        let given = [("disk", "/dev/nvme0n1"), ("way", "free"), ("name", "추 윤선"), ("user", "seon"), ("password", "p w"), ("host", "seonos"), ("timezone", "Asia/Seoul"), ("mode", "light"), ("wallpaper", "sea"), ("scale", "1.25"), ("buttons", "right")];
        let fields = || given.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
        let p = plan(fields(), &[windows()]).ok().unwrap();
        assert_eq!((p.id.as_str(), p.how, p.check()), ("id", How::Free, Ok(())));
        assert_eq!(p.settings, "mode = light\nwallpaper = sea\nscale = 1.25\nbuttons = right\n");
        assert!(plan(fields(), &[]).is_err());
        let mut short = fields();
        short.remove("host");
        assert!(plan(short, &[windows()]).is_err());
    }
}
