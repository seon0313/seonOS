//! 와이파이. NetworkManager 에 맡긴다. 연결하면 저장된 것을 설치할 때 새 시스템으로 옮긴다 (run.rs).

use std::fs;
use std::os::unix::fs::OpenOptionsExt;

use crate::sh;

const SAVED: &str = "/etc/NetworkManager/system-connections";

pub struct Network {
    pub name: String,
    /// 0~3
    pub level: u8,
    pub locked: bool,
}

pub fn list() -> Vec<Network> {
    // 처음엔 아직 찾는 중일 수 있다
    let mut found = parse(&sh::read("nmcli", &["-t", "-f", "SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", "auto"]).unwrap_or_default());
    if wired() {
        found.retain(|n| n.name != WIRED);
        found.insert(0, Network { name: WIRED.into(), level: 3, locked: false });
    }
    found
}

/// 랜선으로 이어져 있을 때 목록 맨 위에 보이는 이름
pub const WIRED: &str = "유선 연결";

/// 랜선으로 이어져 있나
pub fn wired() -> bool {
    plugged(&sh::read("nmcli", &["-t", "-f", "TYPE,STATE", "device"]).unwrap_or_default())
}

fn plugged(text: &str) -> bool {
    text.lines().any(|l| l.strip_prefix("ethernet:").is_some_and(|s| s.starts_with("connected")))
}

fn parse(text: &str) -> Vec<Network> {
    let mut found: Vec<(u32, Network)> = vec![];
    for (signal, rest) in text.lines().filter_map(|l| l.split_once(':')) {
        let Some((security, name)) = rest.split_once(':') else { continue };
        let name = name.replace("\\:", ":").replace("\\\\", "\\");
        let signal = signal.parse().unwrap_or(0);
        // 이름을 숨긴 것, 같은 이름의 약한 공유기
        if name.is_empty() || name.contains('\t') || found.iter().any(|f| f.1.name == name && f.0 >= signal) {
            continue;
        }
        found.retain(|f| f.1.name != name);
        let level = match signal { 0..=24 => 0, 25..=49 => 1, 50..=74 => 2, _ => 3 };
        found.push((signal, Network { name, level, locked: !security.is_empty() }));
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|f| f.1).collect()
}

/// 비밀번호를 명령줄에 적지 않으려고 NetworkManager 의 저장 형식으로 직접 적고(루트만 읽는다) 켜 달라고 한다
pub fn join(name: &str, password: &str) -> Result<(), String> {
    if name == WIRED && wired() {
        return Ok(());
    }
    let security = sh::read("nmcli", &["-g", "SSID,SECURITY", "device", "wifi", "list", "--rescan", "no"]).unwrap_or_default();
    // WPA3 만 되는 공유기. 둘 다 되면 WPA2 방식으로도 이어진다
    let escaped = name.replace('\\', "\\\\").replace(':', "\\:");
    let kinds = security.lines().find_map(|l| l.strip_prefix(&format!("{escaped}:"))).unwrap_or_default();
    let sae = kinds.contains("WPA3") && !kinds.contains("WPA2") && !kinds.contains("WPA1");
    let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid").map_err(|e| e.to_string())?;
    let uuid = uuid.trim();
    let path = format!("{SAVED}/seonos-{uuid}.nmconnection");
    let done = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, keyfile(name, password, uuid, sae).as_bytes()))
        .map_err(|e| format!("{path}: {e}"))
        .and_then(|_| sh::read("nmcli", &["connection", "load", &path]))
        .and_then(|_| sh::read("nmcli", &["--wait", "30", "connection", "up", "uuid", uuid]));
    if done.is_err() {
        // 틀린 비밀번호를 새 시스템까지 가져가지 않게
        let _ = sh::read("nmcli", &["connection", "delete", "uuid", uuid]);
        let _ = fs::remove_file(&path);
    }
    done.map(|_| ())
}

fn keyfile(name: &str, password: &str, uuid: &str, sae: bool) -> String {
    // 이름에는 무슨 바이트든 올 수 있어서 숫자로
    let ssid: String = name.bytes().map(|b| format!("{b};")).collect();
    let id: String = name.chars().filter(|c| !c.is_control()).collect::<String>().replace('\\', "\\\\");
    let mut text = format!("[connection]\nid={id}\nuuid={uuid}\ntype=wifi\n\n[wifi]\nmode=infrastructure\nssid={ssid}\n");
    if !password.is_empty() {
        // 앞의 빈칸은 \s 로 적어야 남는다
        let kept = password.replace('\\', "\\\\");
        let spaces = kept.len() - kept.trim_start_matches(' ').len();
        let kept = "\\s".repeat(spaces) + &kept[spaces..];
        text += &format!("\n[wifi-security]\nkey-mgmt={}\npsk={kept}\n", if sae { "sae" } else { "wpa-psk" });
    }
    text + "\n[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists() {
        let n = parse("80:WPA2:우리집\n30:WPA2:우리집\n60::카페\\: 1층\n90:WPA2:\n10:WPA3:멀리\n");
        let seen: Vec<_> = n.iter().map(|n| (n.name.as_str(), n.level, n.locked)).collect();
        assert_eq!(seen, [("우리집", 3, true), ("카페: 1층", 2, false), ("멀리", 0, true)]);
    }

    #[test]
    fn cable() {
        assert!(plugged("wifi:disconnected\nethernet:connected\nloopback:connected (externally)\n"));
        assert!(!plugged("ethernet:unavailable\nloopback:connected (externally)\nethernet:connecting (getting IP configuration)\n"));
    }

    #[test]
    fn files() {
        let f = keyfile("집;1", "  a\\b", "u", false);
        assert!(f.contains("ssid=236;167;145;59;49;\n") && f.contains("psk=\\s\\sa\\\\b\n"), "{f}");
        assert!(!keyfile("집", "", "u", false).contains("security"));
        assert!(keyfile("집", "x", "u", true).contains("key-mgmt=sae"));
    }
}
