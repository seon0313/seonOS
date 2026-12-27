//! 설치 앱(seon-setup)이 먼저 뜨는 화면: 배경만 있는 화면에 설치 앱이 뜨고, Try seonOS 를 고르면 상단바와 독이 나타난다.
//!
//! - `seon-compositor --setup` - 다른 데스크톱 안의 창으로 **시험**한다. 재시동하면 로그인 화면으로 간다.
//!   설치도 재시동도 가짜다. 이 컴퓨터의 디스크, 계정, 전원, 설정은 바뀌지 않는다:
//!   설치 앱은 가짜 실행부를 쓰고 (setup/src/engine), seonOS 설정은 임시 파일에 두고 기본값에서 시작하고,
//!   재시동과 시스템 종료는 화면만 넘어간다. 로고 메뉴에서 골라도 그렇다 (panel 의 session.rs)
//! - `seon-compositor --session --setup` - 모니터에 바로: 설치 디스크로 켠 화면. 하는 일은 설치 앱에 이은 실행부가 한다

use std::time::{Duration, Instant};

use seon_anim::preset;
use seon_ipc::{Curtain, Setup as Say};
use smithay::{
    desktop::LayerSurface,
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::SERIAL_COUNTER,
};

use crate::{
    login::{terminate, News},
    render::plate::{fade, has_content},
    Seon,
};

/// 설치 앱의 레이어이자 프로그램 이름
pub const LAYER: &str = "seon-setup";

/// 설치 앱이 독으로 들어가기 시작하고 나서 상단바가 나타나기까지
pub const ASIDE: Duration = preset::ms(160);
/// 재시동: 검은 화면에 머무는 시간
const BLACK: Duration = preset::ms(1900);
/// 정말 끝나야 하는데 이만큼 지나도 그대로면 화면을 되돌린다
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Setup {
    pub pid: Option<u32>,
    /// 배경이 그려진 뒤에 설치 앱에게 나타나라고 했나
    told: bool,
}

/// 시작하기 전에. 시험하는 것이면 설정을 임시 파일로 돌린다. 띄우는 프로그램들도 이 환경 변수들을 물려받는다
pub fn prepare(rehearsal: bool) -> std::io::Result<()> {
    std::env::set_var(seon_ipc::SETUP, "1");
    if !rehearsal {
        return Ok(());
    }
    std::env::set_var(seon_ipc::REHEARSAL, "1");
    let dir = seon_ipc::socket_path_for("").with_file_name(format!("seonos-setup-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    std::env::set_var(seon_config::PATH, dir.join("settings.conf"));
    tracing::info!("가짜 설치: 디스크, 계정, 전원, 내 설정은 바뀌지 않는다");
    seon_config::Settings::default().save()
}

impl Seon {
    /// 셸은 미리 띄워 둔다. 바탕화면을 볼 때까지 화면 밖에 있다
    pub fn start_setup(&mut self) {
        self.spawn_shell();
        self.spawn_setup();
    }

    fn spawn_setup(&mut self) {
        let news = self.login.news.clone();
        let pid = self.spawn_alone(LAYER, move |pid| {
            let _ = news.send(News::SetupEnded(pid));
        });
        self.login.setup = Some(Setup { pid, told: false });
    }

    /// 설치 앱이 죽었다. 배경만 있는 화면에 갇히지 않게 다시 띄운다. 바탕화면이 있으면 독에서 다시 열 때
    pub fn setup_ended(&mut self, pid: u32) {
        let Some(setup) = self.login.setup.as_mut().filter(|s| s.pid == Some(pid)) else { return };
        setup.pid = None;
        let _ = self.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, state| {
            if !state.login.desktop && state.login.setup.as_ref().is_some_and(|s| s.pid.is_none()) {
                state.spawn_setup();
            }
            TimeoutAction::Drop
        });
    }

    /// 배경이 그려졌고 설치 앱도 준비됐으면 나타나라고 한다. 설치 디스크에서는 먼저 화면을 넘겨받고 나서 (안 보이는 동안 Welcome 이 지나가지 않게)
    pub fn setup_tick(&mut self) {
        let drawn = self.login.painted && self.layer(LAYER).is_some_and(|l| has_content(&l));
        if !drawn || self.login.setup.is_none() || !self.login.ready() {
            return;
        }
        let Some(setup) = self.login.setup.as_mut().filter(|s| !s.told && s.pid.is_some()) else { return };
        setup.told = true;
        self.focus_setup();
        self.ipc.broadcast(&Say::Appear.to_line());
    }

    /// 설치 앱, 독, 상단바가 보낸 것. 듣고 나서 모두에게 전한다
    pub fn setup_says(&mut self, say: Say) {
        // 재시동한 셈 치고 로그인한 뒤에도 시험은 이어진다
        if let (Say::End { restart }, true) = (&say, self.login.rehearsal) {
            self.end_setup(*restart);
            return self.ipc.broadcast(&say.to_line());
        }
        let Some(setup) = &self.login.setup else { return };
        match say {
            Say::Desktop if !self.login.desktop => self.enter_desktop(),
            Say::Show if setup.pid.is_none() => self.spawn_setup(),
            Say::End { restart } => self.end_setup(restart),
            _ => {}
        }
        self.ipc.broadcast(&say.to_line());
    }

    /// 재시동과 시스템 종료: 끝나는 화면으로. 설치 디스크에서는 실행부가 정말 끝내므로 기다리기만 한다.
    /// 시험하는 중이면 이 컴퓨터는 그대로 두고, 종료면 창을 닫고 재시동이면 로그인 화면으로 간다
    fn end_setup(&mut self, restart: bool) {
        if self.curtain != Curtain::None {
            return;
        }
        self.curtain = Curtain::Off;
        self.set_launcher(false);
        self.clear_focus();
        self.redraw();
        let rehearsal = self.login.rehearsal;
        let _ = self.loop_handle.insert_source(Timer::from_duration(if rehearsal { BLACK } else { PATIENCE }), move |_, _, state| {
            if !rehearsal {
                // 꺼지지 않았다
                state.curtain = Curtain::None;
                state.redraw();
                return TimeoutAction::Drop;
            }
            if !restart {
                state.loop_signal.stop();
                return TimeoutAction::Drop;
            }
            // 검은 화면 뒤에서 모두 끝내고
            state.leave_setup();
            (state.login.desktop, state.login.since) = (false, Instant::now());
            state.spawn_greeter();
            state.close_everything();
            state.redraw();
            TimeoutAction::Drop
        });
    }

    /// 설치 앱을 끝낸다. 이제부터는 설치된 seonOS 인 셈이다
    pub fn leave_setup(&mut self) {
        let Some(setup) = self.login.setup.take() else { return };
        std::env::remove_var(seon_ipc::SETUP);
        if let Some(pid) = setup.pid {
            terminate(pid);
        }
    }

    /// 설치 앱이 창으로 나와 있으면 그 표면
    fn open_setup(&self) -> Option<LayerSurface> {
        self.login.setup.as_ref().filter(|s| s.told)?;
        self.layer(LAYER).filter(|l| !fade(l).borrow().hidden)
    }

    /// 다른 창이나 런처가 앞으로 온다: 설치 앱은 독으로 들어가라 (레이어라서 늘 창들 위에 그려진다)
    pub fn tuck_setup(&mut self) {
        if self.login.desktop && self.open_setup().is_some() {
            self.ipc.broadcast(&Say::Hide.to_line());
        }
    }

    /// 설치 앱이 나와 있으면 키보드를 그쪽으로. 있었나
    pub fn focus_setup(&mut self) -> bool {
        let Some(layer) = self.open_setup() else { return false };
        self.set_keyboard_focus(Some(layer.wl_surface().clone()), SERIAL_COUNTER.next_serial());
        true
    }
}
