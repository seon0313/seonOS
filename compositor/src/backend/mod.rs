//! 백엔드 = 화면 출력 + 입력 장치.
//!
//! - winit : 기존 데스크탑(X11/Wayland) 위에 창으로 띄움. 개발/테스트용.
//! - tty   : 모니터에 바로. DRM/KMS + libinput + logind. 실제 로그인 화면과 세션용 (`--features tty` 로 빌드)

#[cfg(feature = "tty")]
mod drm;
#[cfg(feature = "tty")]
mod seat;
pub mod winit;

use std::time::Duration;

use smithay::{
    desktop::{layer_map_for_output, utils::send_frames_surface_tree},
    output::Output,
    reexports::calloop::EventLoop,
};

use crate::Seon;

/// 다음 프레임을 그려 달라고 하는 함수
pub type Redraw = Box<dyn FnMut(&mut Seon)>;

type Fail = Box<dyn std::error::Error>;

#[cfg(feature = "tty")]
pub fn tty(event_loop: &mut EventLoop<'static, Seon>, state: &mut Seon) -> Result<Redraw, Fail> {
    drm::init(event_loop, state)
}

#[cfg(not(feature = "tty"))]
pub fn tty(_: &mut EventLoop<'static, Seon>, _: &mut Seon) -> Result<Redraw, Fail> {
    Err("모니터에 바로 띄우려면 `--features tty` 로 빌드해야 한다 (README)".into())
}

/// 앱들에게 "다음 프레임 그려도 됨" 알림
fn send_frames(state: &Seon, output: &Output) {
    let time = state.start_time.elapsed();
    for window in state.space.elements() {
        window.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
    for layer in layer_map_for_output(output).layers() {
        layer.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
    if let Some(surface) = state.cursor.surface() {
        send_frames_surface_tree(surface, output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
}
