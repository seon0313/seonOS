//! 서버측 타이틀바(SSD). xdg-decoration 으로 "서버가 그려줘" 한 앱(foot 등)에만 그린다.
//! GTK 처럼 스스로 그리는 앱(CSD)은 gsettings 의 button-layout 으로 같은 배치를 맞춘다 (settings.rs).
//!
//!   mod.rs  - 버튼 배치(표 하나), 클릭 판정, 클릭 처리
//!   draw.rs - 타이틀바 SVG → 텍스처 (창마다 캐시)

mod draw;
pub use draw::{raster, titlebar};

use seon_config::ButtonSide;
use smithay::{
    desktop::Window,
    input::pointer::{Focus, GrabStartData},
    reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode,
    utils::{Logical, Point, Rectangle, Serial},
};

use crate::{wm::MoveSurfaceGrab, Seon};

pub const TITLE_H: i32 = seon_theme::window::TITLEBAR;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Close,
    Minimize,
    Maximize,
}

/// 타이틀바의 어디를 가리키는지
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hit {
    Button(Button),
    Bar,
}

/// 버튼 배치: (버튼, 왼쪽 x, 폭). 그리기와 클릭 판정이 이 표 하나를 같이 쓴다
///   Left  = macOS:   [닫기][최소화][최대화] ......제목......
///   Right = Windows: ......제목...... [최소화][최대화][닫기]
pub fn layout(side: ButtonSide, width: i32) -> [(Button, i32, i32); 3] {
    use Button::*;
    match side {
        ButtonSide::Left => {
            // 신호등: 지름 LIGHT, 간격 LIGHT_GAP. 클릭 영역은 간격까지 포함
            use seon_theme::window::{LIGHT, LIGHT_GAP, LIGHT_INSET};
            let (step, x0) = ((LIGHT + LIGHT_GAP) as i32, (LIGHT_INSET - LIGHT_GAP / 2.0) as i32);
            [(Close, x0, step), (Minimize, x0 + step, step), (Maximize, x0 + 2 * step, step)]
        }
        ButtonSide::Right => {
            let w = 46;
            [(Minimize, width - 3 * w, w), (Maximize, width - 2 * w, w), (Close, width - w, w)]
        }
    }
}

/// 타이틀바 안 좌표(p) → 버튼 또는 빈 바
pub fn hit(side: ButtonSide, width: i32, p: Point<f64, Logical>) -> Hit {
    layout(side, width)
        .into_iter()
        .find(|&(_, x, w)| p.x >= x as f64 && p.x < (x + w) as f64)
        .map_or(Hit::Bar, |(b, ..)| Hit::Button(b))
}

/// 서버측 타이틀바를 그릴 창인지
pub fn is_decorated(window: &Window) -> bool {
    window.toplevel().is_some_and(|t| t.with_pending_state(|s| s.decoration_mode == Some(Mode::ServerSide)))
}

/// 창 위에 붙는 타이틀바 높이 (CSD 창이면 0)
pub fn height(window: &Window) -> i32 {
    if is_decorated(window) { TITLE_H } else { 0 }
}

impl Seon {
    /// 좌표 아래의 타이틀바. 다른 창이나 바/독이 가리고 있으면 None
    pub fn titlebar_at(&self, pos: Point<f64, Logical>) -> Option<(Window, Hit)> {
        if self.top_layer_at(pos) {
            return None;
        }
        for w in self.space.elements().rev() {
            let geo = self.space.element_geometry(w)?;
            let bar = Rectangle::new(geo.loc - Point::from((0, height(w))), (geo.size.w, height(w)).into());
            if bar.to_f64().contains(pos) {
                return Some((w.clone(), hit(self.settings.buttons, geo.size.w, pos - bar.loc.to_f64())));
            }
            if geo.to_f64().contains(pos) {
                return None; // 이 창 본문이 가림
            }
        }
        None
    }

    /// 타이틀바 클릭 처리. 타이틀바가 아니면 false (앱으로 전달)
    pub fn titlebar_press(&mut self, pos: Point<f64, Logical>, button: u32, serial: Serial) -> bool {
        let Some((window, hit)) = self.titlebar_at(pos) else { return false };
        self.focus_window(&window, serial);
        match hit {
            Hit::Button(Button::Close) => window.toplevel().unwrap().send_close(),
            Hit::Button(Button::Minimize) => self.minimize(&window),
            Hit::Button(Button::Maximize) => self.toggle_maximize(&window),
            Hit::Bar => {
                let pointer = self.seat.get_pointer().unwrap();
                let start_data = GrabStartData { focus: None, button, location: pos };
                let initial_window_location = self.space.element_location(&window).unwrap();
                pointer.set_grab(self, MoveSurfaceGrab { start_data, window, initial_window_location }, serial, Focus::Clear);
            }
        }
        true
    }
}
