//! 로그인 서비스 `seon-login`. 컴퓨터를 켜면 systemd 가 루트로 띄운다 (files/seon-login.service).
//!
//!   daemon.rs - 순서: 로그인 화면 띄우기 → 비밀번호 확인 → 세션을 뒤에서 준비 → 배경만 남았을 때 화면 넘기기 → 로그아웃하면 거꾸로
//!   worker.rs - 세션 하나를 맡는 프로그램 (`seon-login --worker`): PAM, 권한 내려놓기, 컴포지터 실행
//!   vt.rs     - 화면(가상 터미널) 고르기와 넘기기
//!
//! 검은 화면이 없는 까닭: 앞 컴포지터가 그린 그림은 다음 컴포지터가 첫 그림을 낼 때까지 화면에 그대로 남는다.
//! 그래서 둘 다 배경만 그리고 있을 때 넘기면 넘어간 것이 보이지 않는다. 앞의 것은 그 뒤에 끝낸다.

mod daemon;
mod vt;
mod worker;

fn main() {
    let failed = match std::env::args().nth(1).as_deref() {
        Some("--worker") => worker::run(),
        None => daemon::run(),
        Some(_) => Err("사용법: seon-login (루트로, 보통은 systemd 가 띄운다)".into()),
    };
    if let Err(e) = failed {
        eprintln!("seon-login: {e}");
        std::process::exit(1);
    }
}
