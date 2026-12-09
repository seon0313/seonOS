//! 시스템 설정. 파일: ~/.config/seonos/settings.conf (한 줄에 `key = value`)
//!
//! 설정 앱이 저장하면, 컴포지터·패널·독은 1초마다 다시 읽어서 반영한다.
//! 새 설정 추가 = 필드 하나 + `parse`/`to_string` 에 한 줄씩.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// 패널·독·런처 뒤 반투명 블러
    pub blur: bool,
    /// UI 애니메이션 (끄면 즉시 바뀜)
    pub animations: bool,
    /// 화면 배율 (1.0, 1.25, 1.5, 2.0 ...)
    pub scale: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { blur: true, animations: true, scale: 1.0 }
    }
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("seonos/settings.conf")
}

impl Settings {
    /// 파일이 없거나 값이 잘못되면 기본값
    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(path()).unwrap_or_default())
    }

    pub fn save(&self) -> std::io::Result<()> {
        let p = path();
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(p, self.to_string())
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let v = v.trim();
            match k.trim() {
                "blur" => s.blur = v == "true",
                "animations" => s.animations = v == "true",
                "scale" => s.scale = v.parse().unwrap_or(1.0f64).clamp(0.5, 4.0),
                _ => {}
            }
        }
        s
    }
}

impl std::fmt::Display for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        writeln!(f, "blur = {}", self.blur)?;
        writeln!(f, "animations = {}", self.animations)?;
        writeln!(f, "scale = {}", self.scale)
    }
}

#[test]
fn roundtrip() {
    let s = Settings { blur: false, animations: true, scale: 1.5 };
    assert_eq!(Settings::parse(&s.to_string()), s);
    assert_eq!(Settings::parse("garbage\nscale = x"), Settings::default());
}
