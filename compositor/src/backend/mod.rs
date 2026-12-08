//! 백엔드 = 화면 출력 + 입력 장치.
//!
//! - winit : 기존 데스크탑(X11/Wayland) 위에 창으로 띄움. 개발/테스트용.
//! - udev  : (TODO) TTY 에서 직접 실행. DRM/KMS + libinput. 실제 로그인 세션용.

pub mod winit;
