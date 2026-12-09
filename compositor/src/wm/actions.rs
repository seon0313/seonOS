//! 창 최대화/복원, 최소화/복원

use std::cell::RefCell;

use smithay::{
    desktop::{layer_map_for_output, Window},
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER},
};

use crate::{decorations, Seon};

/// 최대화 전 위치·크기 (창 user_data 에 보관)
type Restore = RefCell<Option<Rectangle<i32, Logical>>>;

pub fn is_maximized(window: &Window) -> bool {
    window.toplevel().unwrap().with_pending_state(|s| s.states.contains(State::Maximized))
}

impl Seon {
    pub fn toggle_maximize(&mut self, window: &Window) {
        let Some(output) = self.space.outputs().next() else { return };
        let toplevel = window.toplevel().unwrap();
        window.user_data().insert_if_missing(Restore::default);
        let saved = window.user_data().get::<Restore>().unwrap();

        let maximize = !is_maximized(window);
        let (loc, size) = if maximize {
            // 최대화: 바/독을 뺀 영역에서 타이틀바 높이만큼 뺀 크기
            *saved.borrow_mut() = self.space.element_geometry(window);
            let area = layer_map_for_output(output).non_exclusive_zone();
            let h = decorations::height(window);
            (area.loc + Point::from((0, h)), Some((area.size.w, area.size.h - h).into()))
        } else {
            // 복원: 최대화 전 위치·크기 (모르면 앱이 정함)
            match saved.take() {
                Some(rect) => (rect.loc, Some(rect.size)),
                None => (self.space.element_location(window).unwrap_or_default(), None),
            }
        };
        toplevel.with_pending_state(|s| {
            if maximize { s.states.set(State::Maximized) } else { s.states.unset(State::Maximized) };
            s.size = size;
        });
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
        self.space.map_element(window.clone(), loc, true);
    }

    /// 화면에서 내리고 목록에 보관 (Super+Shift+M 으로 복원)
    pub fn minimize(&mut self, window: &Window) {
        let Some(loc) = self.space.element_location(window) else { return };
        self.space.unmap_elem(window);
        self.minimized.push((window.clone(), loc));
        self.focus_top_window();
    }

    /// 마지막으로 최소화한 창 복원
    pub fn restore_minimized(&mut self) {
        if let Some((window, loc)) = self.minimized.pop() {
            self.space.map_element(window.clone(), loc, true);
            self.focus_window(&window, SERIAL_COUNTER.next_serial());
        }
    }

    pub fn focused_window(&self) -> Option<Window> {
        self.seat.get_keyboard()?.current_focus().and_then(|s| self.window_for_surface(&s))
    }
}
