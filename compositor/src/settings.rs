//! 시스템 설정(seon-config) 반영. 설정 앱이나 제어센터가 파일을 저장하면 바로 적용된다.

use seon_config::{ButtonSide, Mode, Settings};
use smithay::reexports::calloop::{
    channel::{channel, Event},
    EventLoop,
};

use crate::{login::Place, Seon};

pub fn init(event_loop: &mut EventLoop<'static, Seon>, state: &mut Seon) {
    state.apply_settings(Settings::load());
    // 로그인 화면을 돌리는 계정에는 앱이 없다
    if !matches!(state.login.place, Place::Greeter(_)) && !state.login.rehearsal {
        state.apply_gtk_buttons();
        state.apply_gtk_mode();
    }
    let (changed, inbox) = channel();
    seon_config::watch(move |new| changed.send(new).is_ok());
    event_loop
        .handle()
        .insert_source(inbox, |event, _, state| {
            if let Event::Msg(new) = event {
                state.apply_settings(new);
            }
        })
        .unwrap();
}

impl Seon {
    fn apply_settings(&mut self, new: Settings) {
        if new.scale != self.scale() {
            self.set_scale(new.scale);
        }
        let buttons_changed = new.buttons != self.settings.buttons;
        let mode_changed = new.mode != self.settings.mode;
        self.settings = new; // blur, 버튼 위치, 색 모드, 바탕화면 등은 그릴 때 이 값을 읽는다
        self.redraw();
        self.share_look();
        // 설치 앱을 시험하면서 고른 것이 바깥 데스크톱까지 바꾸지 않게
        if self.login.rehearsal {
            return;
        }
        if buttons_changed {
            self.apply_gtk_buttons();
        }
        if mode_changed {
            self.apply_gtk_mode();
        }
    }

    /// GTK/libadwaita 앱도 같은 색 모드로
    fn apply_gtk_mode(&self) {
        let (scheme, theme) = match self.settings.mode {
            Mode::Dark => ("prefer-dark", "Adwaita-dark"),
            Mode::Light => ("prefer-light", "Adwaita"),
        };
        self.spawn(&format!("gsettings set org.gnome.desktop.interface color-scheme {scheme}"));
        self.spawn(&format!("gsettings set org.gnome.desktop.interface gtk-theme {theme}"));
    }

    /// GTK 앱이 직접 그리는 타이틀바(CSD)도 같은 버튼 배치를 쓰도록
    fn apply_gtk_buttons(&self) {
        let layout = match self.settings.buttons {
            ButtonSide::Left => "close,minimize,maximize:",
            ButtonSide::Right => ":minimize,maximize,close",
        };
        self.spawn(&format!("gsettings set org.gnome.desktop.wm.preferences button-layout {layout}"));
    }
}
