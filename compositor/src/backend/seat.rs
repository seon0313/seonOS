//! 화면과 입력 장치를 쓸 권한: logind 에 D-Bus 로 부탁한다. 루트가 아니어도 되고, 내 화면이 앞에 있을 때만 열린다.
//!
//! libseat 를 쓰지 않는 까닭: libseat 는 여는 순간 화면을 우리 쪽으로 넘긴다. 우리는 뒤에서 다 준비한 뒤에 넘겨받아야 한다.

use std::collections::HashMap;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use smithay::{
    backend::session::{AsErrno, Session},
    reexports::{
        calloop::channel::{channel, Channel},
        rustix::fs::{major, minor, stat, OFlags},
    },
};
use zbus::{blocking::Connection, blocking::MessageIterator, zvariant, MatchRule};

const LOGIND: &str = "org.freedesktop.login1";
const MANAGER: (&str, &str) = ("/org/freedesktop/login1", "org.freedesktop.login1.Manager");
const SESSION: &str = "org.freedesktop.login1.Session";
const SEAT: (&str, &str) = ("/org/freedesktop/login1/seat/seat0", "org.freedesktop.login1.Seat");
/// 그래픽 장치의 번호
const DRM: u32 = 226;

#[derive(Clone)]
pub struct Logind {
    bus: Connection,
    path: zvariant::OwnedObjectPath,
    active: Arc<AtomicBool>,
    /// 연 장치: fd → 장치 번호
    devices: Arc<Mutex<HashMap<RawFd, (u32, u32)>>>,
}

#[derive(Debug)]
pub struct Refused(zbus::Error);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "logind: {}", self.0)
    }
}

impl std::error::Error for Refused {}

impl From<zbus::Error> for Refused {
    fn from(e: zbus::Error) -> Self {
        Self(e)
    }
}

impl AsErrno for Refused {
    fn as_errno(&self) -> Option<i32> {
        Some(libc::EACCES)
    }
}

impl Logind {
    /// 이 프로그램이 속한 세션을 맡는다. 화면이 우리 것이 되면 true, 남에게 넘어가면 false 가 온다
    pub fn new() -> Result<(Self, Channel<bool>), Refused> {
        let bus = Connection::system()?;
        let path: zvariant::OwnedObjectPath = bus.call_method(Some(LOGIND), MANAGER.0, Some(MANAGER.1), "GetSessionByPID", &(std::process::id(),))?.body().deserialize()?;
        let session = Self { bus, path, active: Default::default(), devices: Default::default() };

        // 놓치는 소식이 없게 먼저 듣기 시작하고 나서 맡는다
        let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(LOGIND)?.path(&session.path)?.interface(SESSION)?.build();
        let signals = MessageIterator::for_match_rule(rule, &session.bus, Some(256))?;
        let (changed, inbox) = channel();
        let s = session.clone();
        std::thread::spawn(move || {
            for signal in signals.flatten() {
                let now = match signal.header().member().map(|m| m.as_str()) {
                    Some("PauseDevice") => {
                        let Ok((major, minor, how)) = signal.body().deserialize::<(u32, u32, String)>() else { continue };
                        if how == "pause" {
                            let _ = s.call("PauseDeviceComplete", &(major, minor));
                        }
                        (major == DRM).then_some(false)
                    }
                    Some("ResumeDevice") => signal.body().deserialize::<(u32, u32, zvariant::Fd)>().ok().and_then(|(major, ..)| (major == DRM).then_some(true)),
                    _ => None,
                };
                let Some(now) = now else { continue };
                s.active.store(now, Ordering::SeqCst);
                if changed.send(now).is_err() {
                    return;
                }
            }
        });
        session.call("TakeControl", &(false,))?;
        Ok((session, inbox))
    }

    fn call<B: serde::Serialize + zvariant::DynamicType>(&self, method: &str, body: &B) -> zbus::Result<zbus::Message> {
        self.bus.call_method(Some(LOGIND), &self.path, Some(SESSION), method, body)
    }
}

impl Session for Logind {
    type Error = Refused;

    fn open(&mut self, path: &Path, _: OFlags) -> Result<OwnedFd, Refused> {
        let device = stat(path).map_err(|e| Refused(zbus::Error::Failure(format!("{}: {e}", path.display()))))?.st_rdev;
        let number = (major(device), minor(device));
        let reply = self.call("TakeDevice", &number)?;
        let (fd, inactive): (zvariant::OwnedFd, bool) = reply.body().deserialize()?;
        let fd = OwnedFd::from(fd);
        if number.0 == DRM {
            self.active.store(!inactive, Ordering::SeqCst);
        }
        self.devices.lock().unwrap().insert(fd.as_raw_fd(), number);
        Ok(fd)
    }

    fn close(&mut self, fd: OwnedFd) -> Result<(), Refused> {
        let number = self.devices.lock().unwrap().remove(&fd.as_raw_fd());
        drop(fd);
        if let Some(number) = number {
            self.call("ReleaseDevice", &number)?;
        }
        Ok(())
    }

    fn change_vt(&mut self, vt: i32) -> Result<(), Refused> {
        self.bus.call_method(Some(LOGIND), SEAT.0, Some(SEAT.1), "SwitchTo", &(vt as u32,))?;
        Ok(())
    }

    fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    fn seat(&self) -> String {
        "seat0".into()
    }
}
