//! 셸 UI(패널, 독)와 주고받는 유닉스 소켓 서버. 형식은 seon-ipc 크레이트.
//!
//!   보내기: 포커스된 앱, 열려 있는 창 목록, 런처가 열리고 닫힘, 로그아웃할지 물어 달라, 로그인 화면이 할 일, 설치 앱
//!   받기:   앱 메뉴를 패널이 띄우는지, 레이어 안 재질 판의 모양, 레이어 숨기기/다시 보이기, 런처 열기/닫기, 복사, 끝나는 화면, 로그인, 설치 앱

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Mutex;

use seon_ipc::{Curtain, Focus, MenuAddress, Request};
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
    focus: Focus,
    windows: Vec<String>,
}

struct Client {
    stream: UnixStream,
    /// 아직 줄이 끝나지 않은 부분
    buffer: Vec<u8>,
    /// 앱 메뉴를 대신 띄우는 클라이언트(패널)인가
    shows_menu: bool,
}

impl Ipc {
    /// 앱 메뉴를 띄우는 패널이 연결돼 있나 → 앱은 자기 메뉴바를 숨겨도 된다
    pub fn menu_shown(&self) -> bool {
        self.clients.iter().any(|c| c.shows_menu)
    }

    pub fn broadcast(&mut self, line: &str) {
        self.clients.retain_mut(|c| c.stream.write_all(line.as_bytes()).is_ok());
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
                let now = state.ipc.focus.to_line() + &seon_ipc::windows_line(&state.ipc.windows) + &state.login.story();
                if stream.write_all(now.as_bytes()).is_ok() {
                    let fd = stream.as_raw_fd();
                    state.ipc.clients.push(Client { stream, buffer: vec![], shows_menu: false });
                    watch_client(state, reader, fd);
                }
            }
            Ok(PostAction::Continue)
        })
        .unwrap();
}

/// 클라이언트가 보내면 읽는다. 연결이 끊기면 목록에서 뺀다
fn watch_client(state: &mut Seon, reader: UnixStream, fd: RawFd) {
    let handle = state.loop_handle.clone();
    handle
        .insert_source(Generic::new(reader, Interest::READ, Mode::Level), move |_, _, state| {
            state.read_ipc();
            let alive = state.ipc.clients.iter().any(|c| c.stream.as_raw_fd() == fd);
            Ok(if alive { PostAction::Continue } else { PostAction::Remove })
        })
        .unwrap();
}

impl Client {
    /// 도착한 줄을 모두 꺼낸다. 연결이 끊겼으면 Err
    fn read(&mut self, out: &mut Vec<Request>) -> Result<(), ()> {
        let mut chunk = [0u8; 4096];
        let result = loop {
            match self.stream.read(&mut chunk) {
                Ok(0) => break Err(()),
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break Ok(()),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => break Err(()),
            }
        };
        if let Some(end) = self.buffer.iter().rposition(|&b| b == b'\n') {
            let mut lines: Vec<u8> = self.buffer.drain(..=end).collect();
            let requests: Vec<Request> = String::from_utf8_lossy(&lines).lines().filter_map(Request::from_line).collect();
            self.shows_menu |= requests.contains(&Request::ShowsMenu);
            out.extend(requests);
            // 비밀번호가 들어 있었을 수도 있다
            seon_login::secret::wipe(&mut lines);
        }
        result
    }
}

impl Seon {
    /// 셸 UI 가 보낸 것을 모두 처리. 레이어가 새 프레임을 낼 때도 먼저 부른다
    /// (셸 UI 는 모양을 먼저 보내고 그리므로, 판 모양과 그림이 같은 프레임에 바뀐다)
    pub fn read_ipc(&mut self) {
        let menu_shown = self.ipc.menu_shown();
        let mut requests = vec![];
        self.ipc.clients.retain_mut(|c| c.read(&mut requests).is_ok());
        for request in requests {
            match request {
                Request::ShowsMenu => {}
                Request::Shape(layer, shape) => {
                    self.next_shapes.insert(layer, shape);
                }
                Request::Hide(layer) => self.set_layer_hidden(&layer, true),
                Request::Show(layer) => self.set_layer_hidden(&layer, false),
                Request::Launcher(open) => self.set_launcher(open),
                Request::Copy(text) => self.copy(text),
                Request::Curtain(curtain) => self.set_curtain(curtain),
                Request::MayLogOut(may) => self.may_log_out(may),
                Request::LoginCheck(user, password) => self.login_check(user, password),
                Request::LoginLeft => self.login_left(),
                Request::Setup(setup) => self.setup_says(setup),
            }
        }
        if menu_shown != self.ipc.menu_shown() {
            self.update_gtk_capabilities();
            // 되돌려 줄 패널이 없어졌는데 검은 화면에 갇히지 않게
            if !self.ipc.menu_shown() {
                self.set_curtain(Curtain::None);
            }
        }
    }

    /// 로그아웃할지 묻는 창을 띄운다 (패널). 물어 줄 패널이 없으면 바로 로그아웃한다
    pub fn ask_log_out(&mut self) {
        if !self.ipc.menu_shown() {
            self.log_out();
            return;
        }
        self.set_launcher(false);
        self.ipc.broadcast(&format!("{}\n", seon_ipc::LOG_OUT));
    }

    /// 키보드 포커스가 바뀌었거나 앱 메뉴 주소가 바뀌면 호출.
    /// 레이어(런처 등)로 간 포커스는 무시 → 패널은 마지막 앱을 계속 표시
    pub fn broadcast_focus(&mut self, surface: Option<&WlSurface>) {
        let focus = match surface {
            None => Focus::default(),
            Some(s) if self.window_for_surface(s).is_some() => focus_info(s),
            Some(_) => return,
        };
        if focus != self.ipc.focus {
            self.ipc.broadcast(&focus.to_line());
            self.ipc.focus = focus;
        }
    }

    pub fn broadcast_launcher(&mut self) {
        let line = seon_ipc::launcher_line(self.launcher, self.launcher_room());
        self.ipc.broadcast(&line);
    }

    /// 창이 열리거나 닫히면 호출 (독의 실행 점, 확인 창의 앱 목록)
    pub fn broadcast_windows(&mut self) {
        let windows = self.space.elements().chain(self.minimized.iter().map(|(w, _)| w));
        let ids: Vec<String> = windows.filter_map(|w| Some(window_id(focus_info(w.toplevel()?.wl_surface())))).collect();
        if ids != self.ipc.windows {
            self.ipc.broadcast(&seon_ipc::windows_line(&ids));
            self.ipc.windows = ids;
        }
    }
}

/// app_id. 알려 주지 않는 앱은 창 제목으로라도 (열린 앱을 셀 때 빠지지 않게)
fn window_id(f: Focus) -> String {
    let id = [f.app_id, f.title].into_iter().map(|s| s.replace(['\t', '\n'], " ")).find(|s| !s.trim().is_empty());
    id.unwrap_or_else(|| "?".into())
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
