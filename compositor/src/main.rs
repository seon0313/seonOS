//! seonOS 컴포지터 진입점.
//!
//! 모듈 구성:
//!   state     - 컴포지터 전역 상태 (Seon)
//!   backend   - 화면 출력/입력 장치 (지금은 winit = 기존 데스크탑 위 창으로 실행)
//!   render    - 화면 그리기 (블러 포함). 백엔드와 무관
//!   handlers  - Wayland 프로토콜 처리 (xdg-shell, layer-shell 등)
//!   cursor    - 마우스 포인터 (앱이 부탁한 모양, 그림, 테마)
//!   input     - 입력 이벤트 → 단축키 or 클라이언트 전달
//!   ipc       - 패널 등 셸 UI 에 포커스 변경 알림 (유닉스 소켓)
//!   keybinds  - 단축키 테이블
//!   settings  - 시스템 설정 반영 (블러, 배율 ...)
//!   wm        - 윈도우 관리 정책 (배치, 포커스, 이동)

mod backend;
mod cursor;
mod decorations;
mod handlers;
mod input;
mod ipc;
mod keybinds;
mod render;
mod settings;
mod state;
mod wm;

use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
pub use state::Seon;

/// 컴포지터와 함께 시작하는 셸 UI
const AUTOSTART: &[&str] = &["seon-panel", "seon-dock"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let mut event_loop: EventLoop<'static, Seon> = EventLoop::try_new()?;
    let display: Display<Seon> = Display::new()?;
    let mut state = Seon::new(&mut event_loop, display);

    let request_redraw = backend::winit::init(&mut event_loop, &mut state)?;
    settings::init(&mut event_loop, &mut state);

    cursor::theme::export();
    let input_method = state.settings.input_method.clone();
    for cmd in AUTOSTART.iter().copied().chain([input_method.as_str()]) {
        state.spawn(cmd);
    }

    // 시작 시 추가로 실행할 프로그램: `seon-compositor -c foot`
    let mut args = std::env::args().skip(1);
    if let (Some("-c" | "--command"), Some(cmd)) = (args.next().as_deref(), args.next()) {
        state.spawn(&cmd);
    }

    tracing::info!("WAYLAND_DISPLAY={:?}", state.socket_name);
    event_loop.run(None, &mut state, |state| {
        state.space.refresh();
        state.popups.cleanup();
        state.recheck_pointer();
        // 바뀐 게 있을 때만 그린다
        if state.dirty {
            request_redraw();
        }
        let _ = state.display_handle.flush_clients();
    })?;
    Ok(())
}
