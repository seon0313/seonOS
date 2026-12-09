//! 셸 UI(패널 등)에 포커스 변경을 알리는 유닉스 소켓 서버. 형식은 seon-ipc 크레이트.

use std::io::Write;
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
    clients: Vec<UnixStream>,
    last: Focus,
}

/// 소켓을 열고 이벤트 루프에 등록
pub fn init(event_loop: &mut EventLoop<Seon>, wayland_display: &str) {
    let path = seon_ipc::socket_path_for(wayland_display);
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).expect("ipc socket");
    listener.set_nonblocking(true).unwrap();

    event_loop
        .handle()
        .insert_source(Generic::new(listener, Interest::READ, Mode::Level), |_, listener, state| {
            while let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_nonblocking(true);
                if stream.write_all(state.ipc.last.to_line().as_bytes()).is_ok() {
                    state.ipc.clients.push(stream);
                }
            }
            Ok(PostAction::Continue)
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
        self.ipc.clients.retain_mut(|c| c.write_all(line.as_bytes()).is_ok());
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
