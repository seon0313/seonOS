//! seonOS 컴포지터 진입점.
//!
//! 모듈 구성:
//!   state     - 컴포지터 전역 상태 (Seon)
//!   backend   - 화면 출력/입력 장치 (winit = 기존 데스크탑 위 창, tty = 모니터에 바로)
//!   render    - 화면 그리기 (블러 포함). 백엔드와 무관
//!   handlers  - Wayland 프로토콜 처리 (xdg-shell, layer-shell 등)
//!   cursor    - 마우스 포인터 (앱이 부탁한 모양, 그림, 테마)
//!   input     - 입력 이벤트 → 단축키 or 클라이언트 전달
//!   ipc       - 패널 등 셸 UI 에 포커스 변경 알림 (유닉스 소켓)
//!   keybinds  - 단축키 테이블
//!   login     - 로그인 화면 ↔ 바탕화면
//!   setup     - 설치 앱을 시험하는 모드 (`--setup`)
//!   settings  - 시스템 설정 반영 (블러, 배율 ...)
//!   wm        - 윈도우 관리 정책 (배치, 포커스, 이동)

mod backend;
mod cursor;
mod decorations;
mod handlers;
mod input;
mod ipc;
mod keybinds;
mod login;
mod render;
mod settings;
mod setup;
mod state;
mod wm;

use login::{Login, Place};
use seon_login::wire::Wire;
use smithay::reexports::{calloop::{channel::channel, EventLoop}, wayland_server::Display};
pub use state::Seon;

const USAGE: &str = "\
seon-compositor [--login | --setup] [-c 명령]
  (없음)      다른 데스크탑 안의 창으로 실행
  --login     창으로, 로그인 화면부터
  --setup     창으로, 설치 앱부터. 가짜 설치라 디스크, 계정, 내 설정은 바뀌지 않는다
  --session   모니터에 바로: 내 세션 (보통은 seon-login 이 띄운다). --setup 과 함께면 설치 디스크의 화면
  --greeter   모니터에 바로: 로그인 화면 (seon-login 이 띄운다)
  -c 명령     시작할 때 함께 실행할 프로그램";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let (mut place, mut desktop, mut command) = (Place::Window, true, None);
    let mut setup = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--login" => desktop = false,
            "--setup" => (desktop, setup) = (false, true),
            "--greeter" => (place, desktop) = (Place::Greeter(Wire::inherited()), false),
            "--session" => (place, desktop) = (Place::Session(Wire::inherited()), false),
            "-c" | "--command" => command = args.next(),
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }

    if setup {
        setup::prepare(matches!(place, Place::Window))?;
    }

    let mut event_loop: EventLoop<'static, Seon> = EventLoop::try_new()?;
    let display: Display<Seon> = Display::new()?;
    let (news, inbox) = channel();
    let window = matches!(place, Place::Window);
    let mut state = Seon::new(&mut event_loop, display, Login::new(place, desktop, setup, news));
    login::init(&mut state, inbox);

    let mut request_redraw: backend::Redraw = if window { backend::winit::init(&mut event_loop, &mut state)? } else { backend::tty(&mut event_loop, &mut state)? };
    settings::init(&mut event_loop, &mut state);

    cursor::theme::export();
    state.start();
    if let Some(command) = command {
        state.spawn(&command);
    }

    tracing::info!("WAYLAND_DISPLAY={:?}", state.socket_name);
    event_loop.run(None, &mut state, |state| {
        state.login_tick();
        state.space.refresh();
        state.popups.cleanup();
        state.recheck_pointer();
        // 바뀐 게 있을 때만 그린다
        if state.dirty {
            request_redraw(state);
        }
        let _ = state.display_handle.flush_clients();
    })?;
    state.finish();
    Ok(())
}
