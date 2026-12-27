use std::{collections::HashMap, ffi::OsString, os::unix::process::CommandExt, sync::Arc};

use smithay::{
    desktop::{PopupManager, Space, Window},
    input::{Seat, SeatState},
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, LoopSignal, Mode, PostAction},
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            Display, DisplayHandle,
        },
    },
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        cursor_shape::CursorShapeManagerState,
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::{
            wlr_layer::WlrLayerShellState,
            xdg::{decoration::XdgDecorationState, XdgShellState},
        },
        shm::ShmState,
        input_method::InputMethodManagerState,
        socket::ListeningSocketSource,
        text_input::TextInputManagerState,
        virtual_keyboard::VirtualKeyboardManagerState,
        viewporter::ViewporterState,
        fractional_scale::FractionalScaleManagerState,
    },
};

/// 컴포지터 전역 상태. 모든 모듈이 `impl Seon { ... }` 으로 기능을 덧붙인다.
pub struct Seon {
    pub start_time: std::time::Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,
    pub loop_signal: LoopSignal,

    /// 창(Window)과 모니터(Output)가 놓이는 2D 평면
    pub space: Space<Window>,
    pub popups: PopupManager,
    pub seat: Seat<Self>,
    /// 셸 UI(패널, 독)와 통신
    pub ipc: crate::ipc::Ipc,
    /// 레이어 이름 → 재질 판 모양. 앱이 새로 알린 모양은 next 에 있다가 그 레이어의 다음 프레임과 함께 옮겨진다
    pub shapes: HashMap<String, seon_ipc::Shape>,
    pub next_shapes: HashMap<String, seon_ipc::Shape>,
    /// 다음에 다시 그려야 하나 (`redraw`). 아무것도 안 바뀌면 그리지 않는다
    pub dirty: bool,
    /// 포인터만 말고 화면 내용도 바뀌었나 (포인터만 움직였으면 판 뒤 블러는 다시 만들지 않는다)
    pub scene_dirty: bool,
    /// 입력기와 앱 사이에서 글자의 순서 지키기
    pub relay: crate::handlers::text_input::Relay,
    /// 마우스 포인터의 모양
    pub cursor: crate::cursor::Cursor,
    /// 런처가 열려 있나 (독이 그린다. 키보드와 바깥 클릭은 wm/ 이 맡는다)
    pub launcher: bool,
    /// 끝나는 화면 (잠자기, 종료)
    pub curtain: seon_ipc::Curtain,
    /// 로그인 화면 ↔ 바탕화면
    pub login: crate::login::Login,
    /// 메뉴 바깥을 눌러 닫은 클릭: 뗄 때도 앱에 전달하지 않는다
    pub swallow_release: bool,
    /// 이 화면(가상 터미널)으로 옮겨 가 달라 (모니터에 바로 띄웠을 때 백엔드가 읽는다)
    pub switch_terminal: Option<i32>,
    /// 마우스가 컴포지터 창 밖에 있나
    pub pointer_outside: bool,
    /// 연결된 GTK 앱들 (메뉴바 숨김 여부를 다시 알리기 위해)
    pub gtk_shells: Vec<crate::handlers::gtk_shell::GtkShell1>,
    pub loop_handle: smithay::reexports::calloop::LoopHandle<'static, Self>,
    /// 최소화된 창과 원래 위치
    pub minimized: Vec<(Window, smithay::utils::Point<i32, smithay::utils::Logical>)>,
    /// 마우스가 올라간 타이틀바 (호버 표시용)
    pub deco_hover: Option<(Window, crate::decorations::Hit)>,

    // Smithay 프로토콜 상태
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub xdg_decoration_state: XdgDecorationState,
    pub layer_shell_state: WlrLayerShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Self>,
    pub data_device_state: DataDeviceState,
    pub viewporter_state: ViewporterState,
    pub fractional_scale_state: FractionalScaleManagerState,
    pub cursor_shape_state: CursorShapeManagerState,

    /// 시스템 설정 (settings.rs 가 갱신)
    pub settings: seon_config::Settings,
}

impl Seon {
    pub fn new(event_loop: &mut EventLoop<'static, Self>, display: Display<Self>, login: crate::login::Login) -> Self {
        let dh = display.handle();

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&dh, "seat0");
        seat.add_keyboard(Default::default(), 200, 25).unwrap();
        seat.add_pointer();

        let socket_name = init_wayland_socket(display, event_loop);
        crate::ipc::init(event_loop, &socket_name.to_string_lossy());
        crate::handlers::appmenu::init(&dh);
        crate::handlers::gtk_shell::init(&dh);
        // 글자 입력기 (handlers/text_input.rs)
        TextInputManagerState::new::<Self>(&dh);
        InputMethodManagerState::new::<Self, _>(&dh, |_| true);
        VirtualKeyboardManagerState::new::<Self, _>(&dh, |_| true);

        Self {
            start_time: std::time::Instant::now(),
            socket_name,
            loop_signal: event_loop.get_signal(),
            space: Space::default(),
            popups: PopupManager::default(),
            seat,
            ipc: Default::default(),
            shapes: Default::default(),
            next_shapes: Default::default(),
            dirty: true,
            scene_dirty: true,
            relay: Default::default(),
            cursor: Default::default(),
            launcher: false,
            curtain: Default::default(),
            login,
            swallow_release: false,
            pointer_outside: false,
            switch_terminal: None,
            gtk_shells: vec![],
            loop_handle: event_loop.handle(),
            minimized: vec![],
            deco_hover: None,

            compositor_state: CompositorState::new::<Self>(&dh),
            xdg_shell_state: XdgShellState::new::<Self>(&dh),
            xdg_decoration_state: XdgDecorationState::new::<Self>(&dh),
            layer_shell_state: WlrLayerShellState::new::<Self>(&dh),
            shm_state: ShmState::new::<Self>(&dh, vec![]),
            output_manager_state: OutputManagerState::new_with_xdg_output::<Self>(&dh),
            seat_state,
            data_device_state: DataDeviceState::new::<Self>(&dh),
            viewporter_state: ViewporterState::new::<Self>(&dh),
            fractional_scale_state: FractionalScaleManagerState::new::<Self>(&dh),
            cursor_shape_state: CursorShapeManagerState::new::<Self>(&dh),
            settings: Default::default(),
            display_handle: dh,
        }
    }

    /// 화면에 보이는 게 바뀌었다 → 이번 이벤트 처리가 끝나면 다시 그린다
    pub fn redraw(&mut self) {
        (self.dirty, self.scene_dirty) = (true, true);
    }

    /// 마우스 포인터만 바뀌었다
    pub fn redraw_pointer(&mut self) {
        self.dirty = true;
    }

    /// 이 컴포지터 안에서 프로그램 실행
    pub fn spawn(&self, cmd: &str) {
        let children = self.login.children.clone();
        // 끝난 것을 빼는 일이 넣는 일보다 앞서지 않게 잡고 있는다
        let mut now = self.login.children.lock().unwrap();
        now.extend(self.run(cmd, move |pid| {
            children.lock().unwrap().remove(&pid);
        }));
    }

    /// 로그아웃해도 끝내지 않을 것 (로그인 화면). 프로세스 번호. 끝나면 `ended` 를 부른다 (다른 스레드에서)
    pub fn spawn_alone(&self, cmd: &str, ended: impl FnOnce(u32) + Send + 'static) -> Option<u32> {
        self.run(cmd, ended)
    }

    /// 그 프로그램이 이끄는 프로세스 그룹의 번호를 돌려준다
    fn run(&self, cmd: &str, ended: impl FnOnce(u32) + Send + 'static) -> Option<u32> {
        let mut parts = cmd.split_whitespace();
        let bin = parts.next()?;
        // 같은 폴더의 seonOS 바이너리 우선 (cargo run 으로 실행해도 seon-panel 등을 찾도록)
        let local = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(bin))).filter(|p| p.exists());
        let bin = local.map_or(bin.into(), |p| p.into_os_string());
        let mut command = std::process::Command::new(bin);
        command.args(parts).env("WAYLAND_DISPLAY", &self.socket_name).envs(crate::cursor::theme::env());
        // 바깥 데스크톱의 입력기로 바로 이어지지 않게 (seonOS 안에서는 Wayland 로만)
        for name in ["GTK_IM_MODULE", "QT_IM_MODULE", "QT_IM_MODULES", "XMODIFIERS"] {
            command.env_remove(name);
        }
        // 그것이 또 띄운 것까지 한꺼번에 끝낼 수 있게 프로세스 그룹을 따로
        command.process_group(0);
        let mut child = command.spawn().map_err(|e| tracing::warn!("failed to spawn {cmd}: {e}")).ok()?;
        let pid = child.id();
        // 종료된 자식 프로세스 회수 (좀비 방지)
        std::thread::spawn(move || {
            let _ = child.wait();
            ended(pid);
        });
        Some(pid)
    }
}

/// Wayland 소켓을 열고 클라이언트 접속/메시지를 이벤트 루프에 연결
fn init_wayland_socket(display: Display<Seon>, event_loop: &mut EventLoop<'static, Seon>) -> OsString {
    let socket = ListeningSocketSource::new_auto().unwrap();
    let socket_name = socket.socket_name().to_os_string();
    let handle = event_loop.handle();

    handle
        .insert_source(socket, |stream, _, state| {
            state
                .display_handle
                .insert_client(stream, Arc::new(ClientState::default()))
                .unwrap();
        })
        .unwrap();

    handle
        .insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, display, state| {
            // Safety: display 를 drop 하지 않음
            unsafe { display.get_mut().dispatch_clients(state).unwrap() };
            Ok(PostAction::Continue)
        })
        .unwrap();

    socket_name
}

#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}
