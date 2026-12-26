//! 포인터를 이름으로 부탁할 줄 모르는 앱은 Xcursor 테마 파일을 읽어 스스로 그린다.
//! 그런 앱도 같은 포인터를 쓰도록, 시작할 때 테마를 실행용 임시 폴더에 만들고 환경 변수로 알려준다.
//! (사용자의 홈이나 시스템 폴더에는 아무것도 만들지 않는다)

use std::path::{Path, PathBuf};
use std::{fs, io};

use seon_icons::cursor::{self, Cursor, SIZE, TURN};
use smithay::input::pointer::CursorIcon;

use super::art;

const NAME: &str = "seonOS";
/// 만들어 두는 화면 배율 (나머지는 앱이 가까운 것을 고른다)
const SCALES: [f64; 5] = [1.0, 1.25, 1.5, 2.0, 3.0];
/// 도는 포인터의 장면 수
const FRAMES: u32 = 16;

fn folder() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
    Path::new(&dir).join("seonos/icons")
}

/// 앱에 넘길 환경 변수. 이 컴포지터가 띄운 앱에만 적용된다
pub fn env() -> [(&'static str, String); 3] {
    let old = std::env::var("XCURSOR_PATH").unwrap_or_else(|_| "~/.local/share/icons:~/.icons:/usr/share/icons:/usr/share/pixmaps".into());
    [("XCURSOR_THEME", NAME.into()), ("XCURSOR_SIZE", SIZE.to_string()), ("XCURSOR_PATH", format!("{}:{old}", folder().display()))]
}

/// 뒤에서 만든다 (수백 밀리초)
pub fn export() {
    std::thread::spawn(|| {
        if let Err(e) = write(&folder()) {
            tracing::warn!("cursor theme: {e}");
        }
    });
}

fn write(icons: &Path) -> io::Result<()> {
    // 다 만든 뒤에 이름을 바꿔서, 반만 쓰인 테마를 앱이 읽지 않게
    let (done, work) = (icons.join(NAME), icons.join(format!(".{NAME}-{}", std::process::id())));
    fs::create_dir_all(work.join("cursors"))?;
    fs::write(work.join("index.theme"), format!("[Icon Theme]\nName={NAME}\nComment=seonOS pointers\n"))?;
    for c in cursor::ALL {
        fs::write(work.join("cursors").join(c.name), encode(c))?;
        for name in names(c) {
            // 다른 이름이 먼저 가져갔으면 그대로 둔다
            let _ = std::os::unix::fs::symlink(c.name, work.join("cursors").join(name));
        }
    }
    let _ = fs::remove_dir_all(&done);
    fs::rename(&work, &done)
}

/// 같은 그림을 쓰는 이름들 (옛 X11 이름까지)
fn names(c: &'static Cursor) -> impl Iterator<Item = &'static str> {
    let css = std::iter::once(c.name).chain(c.also.iter().copied());
    let old = css.filter_map(|n| n.parse::<CursorIcon>().ok()).flat_map(|i| i.alt_names().to_vec());
    c.also.iter().copied().chain(old)
}

/// Xcursor 파일: 머리 + 차례 + 그림들 (모두 32비트 리틀 엔디언)
fn encode(c: &Cursor) -> Vec<u8> {
    const IMAGE: u32 = 0xfffd_0002;
    let frames = if c.spin.is_some() { FRAMES } else { 1 };
    let mut images = vec![];
    for scale in SCALES {
        for f in 0..frames {
            let Some(a) = art::draw(c, f as f64 / frames as f64, scale) else { continue };
            images.push(((SIZE * scale).round() as u32, a));
        }
    }
    let delay = if frames > 1 { TURN as u32 / frames } else { 0 };
    let mut out: Vec<u8> = b"Xcur".to_vec();
    let mut put = |v: &[u32]| out.extend(v.iter().flat_map(|n| n.to_le_bytes()));
    put(&[16, 0x1_0000, images.len() as u32]);
    let mut at = 16 + 12 * images.len() as u32;
    for (size, a) in &images {
        put(&[IMAGE, *size, at]);
        at += 36 + 4 * a.pixels.width() * a.pixels.height();
    }
    for (size, a) in &images {
        put(&[36, IMAGE, *size, 1, a.pixels.width(), a.pixels.height(), a.hot.0 as u32, a.hot.1 as u32, delay]);
        // RGBA → ARGB (작은 자리부터 B G R A)
        for p in a.pixels.pixels() {
            put(&[u32::from_le_bytes([p.blue(), p.green(), p.red(), p.alpha()])]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_has_every_name_once() {
        let dir = std::env::temp_dir().join(format!("seon-cursor-test-{}", std::process::id()));
        write(&dir).unwrap();
        let cursors = dir.join(NAME).join("cursors");
        for name in ["default", "left_ptr", "hand2", "xterm", "watch", "left_ptr_watch", "sb_h_double_arrow", "fleur", "w-resize"] {
            let file = fs::read(cursors.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(&file[..4], b"Xcur");
            // 차례의 마지막 그림이 파일 끝에 딱 맞나
            let int = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
            let last = int(16 + 12 * (int(12) - 1) + 8);
            assert_eq!(last + 36 + 4 * int(last + 16) * int(last + 20), file.len(), "{name}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
