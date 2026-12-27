//! 시스템 설정. 파일: ~/.config/seonos/settings.conf (한 줄에 `key = value`)
//!
//! 설정 앱이나 제어센터가 저장하면, 컴포지터·패널·독은 `watch` 로 바로 알아채서 반영한다.
//! 새 설정 추가 = 필드 하나 + `parse`/`to_string` 에 한 줄씩.

pub mod program;

use std::path::PathBuf;
use std::time::Duration;

pub use seon_theme::Mode;
pub use seon_wallpapers::Wallpaper;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// 패널·독·런처 뒤 반투명 블러
    pub blur: bool,
    /// UI 애니메이션 (끄면 즉시 바뀜)
    pub animations: bool,
    /// 화면 배율 (1.0, 1.25, 1.5, 2.0 ...)
    pub scale: f64,
    /// 창 닫기·최소화·최대화 버튼 위치
    pub buttons: ButtonSide,
    /// 어두운 / 밝은 모드
    pub mode: Mode,
    /// 바탕화면 그림 (밝은·어두운 짝은 mode 를 따라간다)
    pub wallpaper: Wallpaper,
    /// 글자 입력기를 켜는 명령 (비우면 안 켠다). 바꾸면 다음에 시작할 때부터
    pub input_method: String,
}

/// 함께 들어 있는 한글 입력기
pub const INPUT_METHOD: &str = "seon-ime";

/// Left = macOS 식 (왼쪽: 닫기, 최소화, 최대화), Right = Windows 식 (오른쪽: 최소화, 최대화, 닫기)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonSide {
    #[default]
    Left,
    Right,
}

impl Default for Settings {
    fn default() -> Self {
        Self { blur: true, animations: true, scale: 1.0, buttons: ButtonSide::Left, mode: Mode::Dark, wallpaper: Wallpaper::Flute, input_method: INPUT_METHOD.into() }
    }
}

/// 설정 파일을 다른 곳에 두기 (설치 앱을 시험하는 동안 내 설정은 그대로 두려고)
pub const PATH: &str = "SEONOS_SETTINGS";

pub fn path() -> PathBuf {
    if let Some(path) = std::env::var_os(PATH) {
        return path.into();
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("seonos/settings.conf")
}

impl Settings {
    /// 지금 모드의 색
    pub fn palette(&self) -> &'static seon_theme::Palette {
        self.mode.palette()
    }

    /// 파일이 없거나 값이 잘못되면 기본값
    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(path()).unwrap_or_default())
    }

    pub fn save(&self) -> std::io::Result<()> {
        let p = path();
        std::fs::create_dir_all(p.parent().unwrap())?;
        // 다른 프로그램이 반쯤 쓴 파일을 읽지 않도록 임시 파일에 쓰고 이름을 바꾼다
        let tmp = p.with_extension(format!("conf.{}", std::process::id()));
        std::fs::write(&tmp, self.to_string())?;
        std::fs::rename(tmp, p)
    }

    /// 저장된 최신 값에서 일부만 바꿔 저장 (다른 프로그램이 그 사이 바꾼 설정을 덮지 않도록)
    pub fn edit(change: impl FnOnce(&mut Self)) -> std::io::Result<Self> {
        let mut s = Self::load();
        change(&mut s);
        s.save()?;
        Ok(s)
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let v = v.trim();
            match k.trim() {
                "blur" => s.blur = v == "true",
                "animations" => s.animations = v == "true",
                "scale" => s.scale = v.parse().unwrap_or(1.0f64).clamp(0.5, 4.0),
                "wallpaper" => s.wallpaper = Wallpaper::from_id(v),
                "input_method" => s.input_method = v.into(),
                "mode" => s.mode = if v == "light" { Mode::Light } else { Mode::Dark },
                "buttons" => s.buttons = if v == "right" { ButtonSide::Right } else { ButtonSide::Left },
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
        writeln!(f, "scale = {}", self.scale)?;
        writeln!(f, "buttons = {}", if self.buttons == ButtonSide::Right { "right" } else { "left" })?;
        writeln!(f, "mode = {}", if self.mode == Mode::Light { "light" } else { "dark" })?;
        writeln!(f, "wallpaper = {}", self.wallpaper.id())?;
        writeln!(f, "input_method = {}", self.input_method)
    }
}

/// 설정이 바뀔 때마다 새 값으로 `changed` 를 부른다 (따로 도는 스레드에서). 가만히 있을 땐 깨어나지 않는다.
/// `changed` 가 false 를 돌려주면 그만 본다
pub fn watch(changed: impl FnMut(Settings) -> bool + Send + 'static) {
    std::thread::spawn(move || {
        let mut last = Settings::load();
        let mut changed = changed;
        let mut reload = move || {
            let new = Settings::load();
            new == last || {
                last = new.clone();
                changed(new)
            }
        };
        if let Err(e) = watch_dir(&mut reload) {
            eprintln!("설정 파일 감시 실패, 1초마다 확인: {e}");
            while reload() {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    });
}

/// 파일이 아니라 폴더를 본다 (저장할 때마다 파일이 새것으로 바뀌므로)
fn watch_dir(reload: &mut impl FnMut() -> bool) -> std::io::Result<()> {
    use inotify::{Inotify, WatchMask};
    let file = path();
    let dir = file.parent().unwrap();
    std::fs::create_dir_all(dir)?;
    let mut inotify = Inotify::init()?;
    inotify.watches().add(dir, WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::DELETE)?;
    // 감시를 시작하기 직전에 바뀐 것
    let mut buf = [0; 4096];
    loop {
        if !reload() {
            return Ok(());
        }
        let _ = inotify.read_events_blocking(&mut buf)?;
    }
}

#[test]
fn roundtrip() {
    let s = Settings { blur: false, animations: true, scale: 1.5, buttons: ButtonSide::Right, mode: Mode::Light, wallpaper: Wallpaper::Sea, input_method: "fcitx5 --replace".into() };
    assert_eq!(Settings::parse(&s.to_string()), s);
    assert_eq!(Settings::parse("garbage\nscale = x"), Settings::default());
}
