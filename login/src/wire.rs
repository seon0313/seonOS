//! 유닉스 소켓 위의 줄 단위 말. 한 줄 = 메시지 하나, 필드는 탭으로 구분.
//!
//! 컴포지터(로그인 화면) → 서비스
//!   ready                    로그인 화면을 그릴 준비가 됐다 (아직 화면에 없어도)
//!   check <TAB> 이름 <TAB> 비밀번호
//!   left                     로그인 요소가 모두 사라지고 배경만 남았다
//!   shown                    화면을 넘겨받아 첫 그림이 나갔다
//! 서비스 → 컴포지터(로그인 화면)
//!   who <TAB> 이름 <TAB> 보일 이름 …
//!   refused <TAB> 까닭
//!   leave                    세션이 준비됐다. 로그인 요소를 거둬도 된다
//!
//! 컴포지터(내 세션) → 서비스
//!   ready                    상단바와 독까지 준비됐다
//!   shown                    화면을 넘겨받아 첫 그림이 나갔다
//!   look <TAB> 설정 …        로그인 화면도 같은 배경, 색 모드로
//!   may-log-out <TAB> 1 | 0  로그아웃할지 묻고 있다: 로그인 화면을 뒤에서 준비해 달라 / 안 하기로 했다
//!   log-out                  로그아웃한다 (로그인 화면이 아직 없으면 준비해 달라)
//!   gone                     창과 셸이 모두 사라지고 배경만 남았다
//!
//! 서비스 ↔ 세션을 여는 프로그램(worker): user, password, open, stop / ok, refused, opened

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

use crate::secret::wipe;

/// 물려받은 소켓의 번호가 적힌 환경 변수
pub const ENV: &str = "SEON_LOGIN_FD";

#[derive(Debug)]
pub struct Wire {
    stream: UnixStream,
    /// 아직 줄이 끝나지 않은 부분
    buffer: Vec<u8>,
}

impl Wire {
    pub fn new(stream: UnixStream) -> Self {
        let _ = stream.set_nonblocking(true);
        Self { stream, buffer: vec![] }
    }

    /// 서비스가 물려준 소켓. 자식 프로그램에는 더 물려주지 않는다
    pub fn inherited() -> Option<Self> {
        let fd: RawFd = std::env::var(ENV).ok()?.parse().ok()?;
        std::env::remove_var(ENV);
        // Safety: 서비스가 이 번호로 소켓을 열어 두었다
        let kind = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        (kind == 0).then(|| Self::new(UnixStream::from(unsafe { OwnedFd::from_raw_fd(fd) })))
    }

    pub fn stream(&self) -> &UnixStream {
        &self.stream
    }

    pub fn fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }

    /// 상대가 없어졌으면 조용히 버린다 (끊김은 읽을 때 안다)
    pub fn send(&mut self, fields: &[&str]) {
        let mut line = String::with_capacity(fields.iter().map(|f| f.len() + 1).sum());
        for (i, f) in fields.iter().enumerate() {
            if i > 0 {
                line.push('\t');
            }
            line.extend(f.chars().filter(|c| *c != '\n'));
        }
        line.push('\n');
        let _ = self.stream.write_all(line.as_bytes());
        // 비밀번호가 들어 있었을 수도 있다
        wipe(unsafe { line.as_bytes_mut() });
    }

    /// 도착한 줄들. 연결이 끊겼으면 두 번째가 false
    pub fn receive(&mut self) -> (Vec<String>, bool) {
        let mut chunk = [0u8; 4096];
        let open = loop {
            match self.stream.read(&mut chunk) {
                Ok(0) => break false,
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break true,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => break false,
            }
        };
        let mut lines = vec![];
        while let Some(end) = self.buffer.iter().position(|&b| b == b'\n') {
            lines.push(String::from_utf8_lossy(&self.buffer[..end]).into_owned());
            wipe(&mut self.buffer[..=end]);
            self.buffer.drain(..=end);
        }
        wipe(&mut chunk);
        (lines, open)
    }
}

#[test]
fn lines_survive_cuts() {
    let (a, b) = UnixStream::pair().unwrap();
    let (mut a, mut b) = (Wire::new(a), Wire::new(b));
    a.send(&["check", "seon", "pa\tss word"]);
    a.stream.write_all(b"lef").unwrap();
    assert_eq!(b.receive(), (vec!["check\tseon\tpa\tss word".to_string()], true));
    a.stream.write_all(b"t\n").unwrap();
    drop(a);
    assert_eq!(b.receive(), (vec!["left".to_string()], false));
}
