//! 이 컴퓨터의 디스크. 읽기만 한다.

use serde::Deserialize;

use crate::{live, sh, Disk, Part, Refused, NEEDED};

/// 파티션은 1MiB 자리에 맞춘다
pub const MIB: u64 = 1 << 20;
/// 빈 공간에 설치할 때 새로 만들 수도 있는 EFI 파티션
pub const ESP: u64 = 512 * MIB;

pub const ESP_TYPE: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
/// Windows 복구, 예약(MSR), 리눅스의 BIOS 부팅 자리
const SYSTEM_TYPES: [&str; 3] = ["de94bba4-06d1-4d40-a16a-bfd50179d6ac", MSR_TYPE, "21686148-6449-6e6f-744e-656564454649"];
const MSR_TYPE: &str = "e3c9e316-0b5c-4db8-817d-f92df00215ae";

#[derive(Deserialize)]
struct Blocks {
    blockdevices: Vec<Block>,
}

/// lsblk 의 한 줄. 없는 값은 null
#[derive(Deserialize, Default)]
#[serde(default)]
struct Block {
    path: String,
    #[serde(rename = "type")]
    what: String,
    size: u64,
    start: Option<u64>,
    #[serde(rename = "log-sec")]
    sector: Option<u64>,
    model: Option<String>,
    vendor: Option<String>,
    serial: Option<String>,
    wwn: Option<String>,
    tran: Option<String>,
    rm: bool,
    hotplug: bool,
    ro: bool,
    pttype: Option<String>,
    ptuuid: Option<String>,
    parttype: Option<String>,
    fstype: Option<String>,
    label: Option<String>,
    partlabel: Option<String>,
    mountpoints: Vec<Option<String>>,
    children: Vec<Block>,
}

/// NAME 이 있어야 파티션이 디스크의 children 으로 들어온다. 없으면 lsblk 는 모두 한 줄로 늘어놓는다
const COLUMNS: &str = "NAME,PATH,TYPE,SIZE,START,LOG-SEC,MODEL,VENDOR,SERIAL,WWN,TRAN,RM,HOTPLUG,RO,PTTYPE,PTUUID,PARTTYPE,FSTYPE,LABEL,PARTLABEL,MOUNTPOINTS";

pub fn list() -> Result<Vec<Disk>, String> {
    // 방금 꽂은 디스크까지
    let _ = sh::read("udevadm", &["settle", "--timeout=5"]);
    let text = sh::read("lsblk", &["-Jbo", COLUMNS])?;
    parse(&text, live::media().as_deref(), std::path::Path::new("/sys/firmware/efi").exists())
}

fn parse(text: &str, media: Option<&str>, uefi: bool) -> Result<Vec<Disk>, String> {
    let blocks: Blocks = serde_json::from_str(text).map_err(|e| format!("디스크 목록을 읽지 못했다: {e}"))?;
    Ok(blocks.blockdevices.iter().filter(|b| b.what == "disk" && b.size > 0 && !b.path.starts_with("/dev/zram")).map(|b| disk(b, media, uefi)).collect())
}

fn text(s: &Option<String>) -> &str {
    s.as_deref().unwrap_or_default().trim()
}

fn disk(b: &Block, media: Option<&str>, uefi: bool) -> Disk {
    let sector = b.sector.unwrap_or(512);
    let table = text(&b.pttype).to_owned();
    let mut parts: Vec<Part> = b
        .children
        .iter()
        .filter(|c| c.what == "part")
        .map(|c| Part {
            path: c.path.clone(),
            // lsblk 의 START 는 늘 512 바이트 단위다
            start: c.start.unwrap_or(0) * 512,
            size: c.size,
            label: [&c.label, &c.partlabel].map(text).into_iter().find(|t| !t.is_empty()).unwrap_or_default().to_owned(),
            kind: text(&c.fstype).to_owned(),
            efi: text(&c.parttype) == ESP_TYPE,
            system: SYSTEM_TYPES.contains(&text(&c.parttype)),
        })
        .collect();
    parts.sort_by_key(|p| p.start);

    let refused = if media == Some(b.path.as_str()) {
        Some(Refused::InstallMedia)
    } else if b.ro {
        Some(Refused::ReadOnly)
    } else if in_use(b) {
        Some(Refused::InUse)
    } else if b.size < NEEDED {
        Some(Refused::TooSmall)
    } else {
        None
    };
    // 있던 것 옆에: UEFI 로 켰고 GPT 일 때만. 옛 방식(MBR)은 Windows 의 부팅 코드를 덮어써야 해서 하지 않는다
    let free = (refused.is_none() && uefi && table == "gpt" && !parts.is_empty())
        .then(|| gap(b.size, sector, &parts).1)
        .filter(|&g| g >= NEEDED);
    let removable = b.rm || b.hotplug || text(&b.tran) == "usb";
    let name = [text(&b.vendor), text(&b.model)].join(" ");
    Disk {
        path: b.path.clone(),
        id: [&b.wwn, &b.serial, &b.ptuuid].map(text).join("/") + &format!("/{}/{}", b.size, parts.iter().map(|p| format!("{}+{}", p.start, p.size)).collect::<Vec<_>>().join(",")),
        // lsblk 는 이름의 빈칸을 _ 로 줄 때가 있다. SATA 는 vendor 가 늘 ATA 다
        name: name.trim().trim_start_matches("ATA ").replace('_', " ").trim().to_owned(),
        bus: match text(&b.tran) {
            "nvme" => "NVMe".into(),
            "sata" | "ata" => "SATA".into(),
            "usb" => "USB".into(),
            _ if b.path.starts_with("/dev/mmcblk") => "SD".into(),
            t => t.to_uppercase(),
        },
        size: b.size,
        removable,
        table,
        systems: systems(b),
        parts,
        free,
        refused,
    }
}

/// 마운트됐거나, 다른 것(LVM, RAID, 암호화)이 얹혀 있나
fn in_use(b: &Block) -> bool {
    b.mountpoints.iter().any(|m| m.is_some()) || b.children.iter().any(|c| c.what != "part" || in_use(c))
}

fn systems(b: &Block) -> Vec<String> {
    let has = |f: &dyn Fn(&Block) -> bool| b.children.iter().any(f);
    let mut found = vec![];
    if has(&|c| text(&c.parttype) == MSR_TYPE) || has(&|c| matches!(text(&c.fstype), "ntfs" | "BitLocker") && text(&c.parttype) == "0x7") {
        found.push("Windows".to_owned());
    }
    if has(&|c| text(&c.fstype) == "apfs") {
        found.push("macOS".to_owned());
    }
    if has(&|c| matches!(text(&c.fstype), "ext4" | "btrfs" | "xfs" | "crypto_LUKS" | "LVM2_member")) {
        found.push("Linux".to_owned());
    }
    found
}

/// 빈 공간마다 (시작, 크기). 시작과 끝을 1MiB 에 맞춘다
pub fn gaps(size: u64, sector: u64, parts: &[Part]) -> Vec<(u64, u64)> {
    // 앞에는 표, 뒤에는 표의 사본(33 섹터)이 있다
    let end = size.saturating_sub(33 * sector.max(512)) / MIB * MIB;
    let mut at = MIB;
    let mut found = vec![];
    for (start, stop) in parts.iter().map(|p| (p.start, p.start + p.size)).chain([(end, end)]) {
        let start = start / MIB * MIB;
        if start > at {
            found.push((at, start - at));
        }
        at = at.max(stop.div_ceil(MIB) * MIB);
    }
    found
}

/// 가장 큰 빈 공간
pub fn gap(size: u64, sector: u64, parts: &[Part]) -> (u64, u64) {
    gaps(size, sector, parts).into_iter().max_by_key(|g| g.1).unwrap_or((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: u64 = 1_000_000_000;

    fn part(start: u64, size: u64) -> Part {
        Part { path: String::new(), start, size, label: String::new(), kind: String::new(), efi: false, system: false }
    }

    #[test]
    fn gaps() {
        assert_eq!(gap(100 * MIB, 512, &[]), (MIB, 98 * MIB));
        // 가운데가 가장 크다
        assert_eq!(gap(1000 * MIB, 512, &[part(MIB, 10 * MIB), part(700 * MIB, 299 * MIB)]), (11 * MIB, 689 * MIB));
        // 맞지 않는 자리에서 끝나면 다음 1MiB 부터
        assert_eq!(gap(1000 * MIB, 512, &[part(MIB, 10 * MIB + 1)]).0, 12 * MIB);
        // 꽉 찬 디스크
        assert_eq!(gap(100 * MIB, 512, &[part(MIB, 99 * MIB)]).1, 0);
    }

    fn sample(extra: &str) -> String {
        format!(
            r#"{{"blockdevices":[
            {{"path":"/dev/loop0","type":"loop","size":1000,"start":null,"rm":false,"hotplug":false,"ro":true,"mountpoints":["/run/x"]}},
            {{"path":"/dev/nvme0n1","type":"disk","size":{},"start":null,"log-sec":512,"model":"Samsung SSD 980","vendor":null,"serial":"S1","wwn":"eui.1","tran":"nvme","rm":false,"hotplug":false,"ro":false,"pttype":"gpt","ptuuid":"u1","mountpoints":[null],
              "children":[
                {{"path":"/dev/nvme0n1p1","type":"part","size":104857600,"start":2048,"parttype":"{ESP_TYPE}","fstype":"vfat","mountpoints":[null],"rm":false,"hotplug":false,"ro":false}},
                {{"path":"/dev/nvme0n1p2","type":"part","size":16777216,"start":206848,"parttype":"{MSR_TYPE}","mountpoints":[null],"rm":false,"hotplug":false,"ro":false}},
                {{"path":"/dev/nvme0n1p3","type":"part","size":{},"start":239616,"fstype":"ntfs","label":"Windows","mountpoints":[{extra}],"rm":false,"hotplug":false,"ro":false}}
              ]}}]}}"#,
            500 * G,
            400 * G / MIB * MIB
        )
    }

    #[test]
    fn beside_windows() {
        let d = &parse(&sample("null"), None, true).unwrap()[0];
        assert_eq!((d.path.as_str(), d.name.as_str(), d.refused), ("/dev/nvme0n1", "Samsung SSD 980", None));
        assert_eq!(d.systems, ["Windows"]);
        assert!(d.free.unwrap() > 99 * G && d.free.unwrap() < 100 * G);
        assert_eq!(d.parts[2].label, "Windows");
        assert_eq!(d.parts.iter().map(|p| p.efi).collect::<Vec<_>>(), [true, false, false]);
        // 옛 방식으로 켰으면 옆에 설치하지 않는다
        assert_eq!(parse(&sample("null"), None, false).unwrap()[0].free, None);
    }

    #[test]
    fn refusals() {
        let of = |media, extra| parse(&sample(extra), media, true).unwrap()[0].refused;
        assert_eq!(of(Some("/dev/nvme0n1"), "null"), Some(Refused::InstallMedia));
        assert_eq!(of(None, "\"/mnt\""), Some(Refused::InUse));
        assert_eq!(parse(&sample("\"/mnt\""), None, true).unwrap()[0].free, None);
    }
}
