//! 켜진 seonOS ISO 안인가. 디스크를 지우는 일은 이것을 통과해야만 시작한다.

use std::path::{Path, PathBuf};

/// ISO 를 만들 때 정한 폴더 이름 (iso/stage-image.sh 와 같아야 한다)
const BASE: &str = "seonos";
const MEDIA: &str = "/run/archiso/bootmnt";

pub struct Live {
    /// 디스크에 풀 시스템
    pub image: PathBuf,
}

/// 부팅할 때 우리 ISO 로 켰다고 적혀 있고, 그 ISO 가 붙어 있고, 지금 루트가 그 위에 얹은 임시 파일 시스템일 때만
pub fn find() -> Result<Live, String> {
    let no = |why: &str| Err(format!("seonOS 설치 USB 로 켠 컴퓨터가 아니다 ({why}). 아무것도 바꾸지 않았다"));
    let line = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    if !line.split_whitespace().any(|w| w.strip_prefix("archisobasedir=") == Some(BASE)) {
        return no("부팅 명령");
    }
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    // 같은 자리에 겹쳐 있으면 마지막 것이 보인다
    let kind = |at: &str| mounts.lines().rev().filter_map(|l| l.split(' ').nth(1).zip(l.split(' ').nth(2))).find(|m| m.0 == at).map(|m| m.1);
    if kind("/") != Some("overlay") {
        return no("루트");
    }
    let image = Path::new(MEDIA).join(BASE).join(std::env::consts::ARCH).join("airootfs.sfs");
    if !image.is_file() {
        return no("시스템 그림");
    }
    Ok(Live { image })
}

/// ISO 가 들어 있는 디스크 (/dev/sdb). 가상 머신의 CD 면 /dev/sr0
pub fn media() -> Option<String> {
    let mounts = std::fs::read_to_string("/proc/self/mounts").ok()?;
    let from = mounts.lines().find_map(|l| l.split(' ').nth(1).filter(|&m| m == MEDIA).and(l.split(' ').next()))?;
    let parent = crate::sh::read("lsblk", &["-ndo", "PKNAME", from]).unwrap_or_default();
    Some(match parent.trim() {
        "" => from.to_owned(),
        p => format!("/dev/{p}"),
    })
}
