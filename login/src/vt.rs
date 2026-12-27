//! 가상 터미널: 컴포지터마다 하나씩 쓴다. Ctrl+Alt+F1~F12 로 오가는 그 화면들.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

const VT_OPENQRY: libc::c_ulong = 0x5600;
const VT_GETSTATE: libc::c_ulong = 0x5603;
const VT_ACTIVATE: libc::c_ulong = 0x5606;

fn open(path: &str) -> io::Result<File> {
    OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOCTTY | libc::O_CLOEXEC).open(path)
}

pub fn path(vt: i32) -> String {
    format!("/dev/tty{vt}")
}

/// 아무도 쓰지 않는 것을 골라 연다. 열고 있는 동안은 다른 데서 쓰지 않는다
pub fn free() -> io::Result<(i32, File)> {
    let console = open("/dev/tty0")?;
    let mut vt: libc::c_int = -1;
    // Safety: 정수 하나를 써 준다
    if unsafe { libc::ioctl(console.as_raw_fd(), VT_OPENQRY as _, &mut vt) } < 0 || vt < 1 {
        return Err(io::Error::last_os_error());
    }
    Ok((vt, open(&path(vt))?))
}

/// 지금 화면에 나와 있는 것
pub fn current() -> io::Result<i32> {
    let mut state = [0u16; 3];
    // Safety: struct vt_stat = u16 셋 (첫째가 지금 것)
    if unsafe { libc::ioctl(open("/dev/tty0")?.as_raw_fd(), VT_GETSTATE as _, &mut state) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(state[0].into())
}

/// 화면을 넘긴다. 다 넘어간 것은 그 컴포지터가 `shown` 으로 알려준다
pub fn activate(vt: i32) {
    let done = open("/dev/tty0").and_then(|c| match unsafe { libc::ioctl(c.as_raw_fd(), VT_ACTIVATE as _, vt) } {
        r if r < 0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    });
    if let Err(e) = done {
        eprintln!("화면을 tty{vt} 로 넘기지 못했다: {e}");
    }
}

/// 세션의 제어 터미널로 삼는다 (setsid 뒤에)
pub fn control(vt: i32) -> io::Result<File> {
    let tty = open(&path(vt))?;
    if unsafe { libc::ioctl(tty.as_raw_fd(), libc::TIOCSCTTY, 0) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(tty)
}
