//! 시스템 설정(seon-config) 반영. 설정 앱이 파일을 저장하면 1초 안에 적용된다.

use std::time::Duration;

use seon_config::Settings;
use smithay::reexports::calloop::{
    timer::{TimeoutAction, Timer},
    EventLoop,
};

use crate::Seon;

pub fn init(event_loop: &mut EventLoop<'static, Seon>, state: &mut Seon) {
    state.apply_settings(Settings::load());
    event_loop
        .handle()
        .insert_source(Timer::immediate(), |_, _, state| {
            let new = Settings::load();
            if new != state.settings {
                state.apply_settings(new);
            }
            TimeoutAction::ToDuration(Duration::from_secs(1))
        })
        .unwrap();
}

impl Seon {
    fn apply_settings(&mut self, new: Settings) {
        if new.scale != self.scale() {
            self.set_scale(new.scale);
        }
        self.settings = new; // blur 등은 렌더링할 때 이 값을 읽는다
    }
}
