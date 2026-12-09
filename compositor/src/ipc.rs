//! 셸 UI(패널 등)에 포커스 변경을 알리는 유닉스 소켓 서버. 형식은 seon-ipc 크레이트.

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Mutex;

use seon_ipc::{Focus, MenuAddress};
use smithay::{
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use crate::Seon;

#[derive(Default)]
pub struct Ipc {
    clients: Vec<Client>,
    last: Focus,
}

struct Client {
    stream: UnixStream,
    /// 앱 메뉴를 대신 띄우는 클라이언트(패널)인가
    shows_menu: bool,
}

impl Ipc {
    /// 앱 메뉴를 띄우는 패널이 연결돼 있나 → 앱은 자기 메뉴바를 숨겨도 된다
    pub fn menu_shown(&self) -> bool {
        self.clients.iter().any(|c| c.shows_menu)
    }
}

/// 소켓을 열고 이벤트 루프에 등록
pub fn init(event_loop: &mut EventLoop<'static, Seon>, wayland_display: &str) {
    let path = seon_ipc::socket_path_for(wayland_display);
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).expect("ipc socket");
    listener.set_nonblocking(true).unwrap();

    event_loop
        .handle()
        .insert_source(Generic::new(listener, Interest::READ, Mode::Level), |_, listener, state| {
            while let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_nonblocking(true);
                let Ok(reader) = stream.try_clone() else { continue };
                if stream.write_all(state.ipc.last.to_line().as_bytes()).is_ok() {
                    let fd = stream.as_raw_fd();
                    state.ipc.clients.push(Client { stream, shows_menu: false });
                    watch_client(state, reader, fd);
                }
            }
            Ok(PostAction::Continue)
        })
        .unwrap();
}

/// 클라이언트가 보내는 줄을 읽는다. 연결이 끊기면 목록에서 뺀다
fn watch_client(state: &mut Seon, reader: UnixStream, fd: RawFd) {
    let handle = state.loop_handle.clone();
    handle
        .insert_source(Generic::new(reader, Interest::READ, Mode::Level), move |_, stream, state| {
            let mut buf = [0u8; 256];
            let closed = match (&**stream).read(&mut buf) {
                Ok(0) => true,
                Ok(n) => {
                    if String::from_utf8_lossy(&buf[..n]).contains(seon_ipc::SHOWS_MENU.trim()) {
                        state.ipc.clients.iter_mut().filter(|c| c.stream.as_raw_fd() == fd).for_each(|c| c.shows_menu = true);
                    }
                    false
                }
                Err(e) => e.kind() != ErrorKind::WouldBlock,
            };
            if closed {
                state.ipc.clients.retain(|c| c.stream.as_raw_fd() != fd);
            }
            state.update_gtk_capabilities();
            Ok(if closed { PostAction::Remove } else { PostAction::Continue })
        })
        .unwrap();
}

impl Seon {
    /// 키보드 포커스가 바뀌었거나 앱 메뉴 주소가 바뀌면 호출.
    /// 레이어(런처 등)로 간 포커스는 무시 → 패널은 마지막 앱을 계속 표시
    pub fn broadcast_focus(&mut self, surface: Option<&WlSurface>) {
        let focus = match surface {
            None => Focus::default(),
            Some(s) if self.window_for_surface(s).is_some() => focus_info(s),
            Some(_) => return,
        };
        if focus == self.ipc.last {
            return;
        }
        let line = focus.to_line();
        self.ipc.clients.retain_mut(|c| c.stream.write_all(line.as_bytes()).is_ok());
        self.ipc.last = focus;
    }
}

fn focus_info(surface: &WlSurface) -> Focus {
    let (app_id, title) = with_states(surface, |s| {
        let data = s.data_map.get::<XdgToplevelSurfaceData>().unwrap().lock().unwrap();
        (data.app_id.clone().unwrap_or_default(), data.title.clone().unwrap_or_default())
    });
    Focus { app_id, title, menu: menu_address(surface) }
}

/// 앱이 알려준 메뉴 주소를 표면에 저장 (appmenu, gtk_shell 핸들러가 호출)
pub fn set_menu_address(state: &mut Seon, surface: &WlSurface, address: Option<MenuAddress>) {
    with_states(surface, |s| {
        s.data_map.insert_if_missing_threadsafe(|| Mutex::new(None::<MenuAddress>));
        *s.data_map.get::<Mutex<Option<MenuAddress>>>().unwrap().lock().unwrap() = address;
    });
    // 포커스된 창이면 패널에 다시 알림
    let focused = state.seat.get_keyboard().unwrap().current_focus();
    if focused.as_ref() == Some(surface) {
        state.broadcast_focus(focused.as_ref());
    }
}

fn menu_address(surface: &WlSurface) -> Option<MenuAddress> {
    with_states(surface, |s| s.data_map.get::<Mutex<Option<MenuAddress>>>()?.lock().unwrap().clone())
}
