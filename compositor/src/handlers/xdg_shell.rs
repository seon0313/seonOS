use smithay::{
    delegate_xdg_shell,
    desktop::{find_popup_root_surface, get_popup_toplevel_coords, PopupKind, Window},
    input::{pointer::Focus, Seat},
    reexports::wayland_server::protocol::{wl_seat, wl_surface::WlSurface},
    utils::{Point, Serial, SERIAL_COUNTER},
    wayland::{
        compositor::with_states,
        shell::xdg::{PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState, XdgToplevelSurfaceData},
    },
};

use crate::{
    decorations,
    wm::{is_maximized, MoveSurfaceGrab},
    Seon,
};

impl XdgShellHandler for Seon {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        self.place_new_window(Window::new_wayland_window(surface));
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.minimized.retain(|(w, _)| w.toplevel() != Some(&surface));
        // 사라지는 창에 다시 포커스를 주지 않게 먼저 뺀다
        if let Some(window) = self.window_for_surface(surface.wl_surface()) {
            self.space.unmap_elem(&window);
        }
        self.redraw();
        self.focus_top_window();
        self.broadcast_windows();
    }

    fn app_id_changed(&mut self, _: ToplevelSurface) {
        self.broadcast_windows();
    }

    fn new_popup(&mut self, surface: PopupSurface, _: PositionerState) {
        self.unconstrain_popup(&surface);
        let _ = self.popups.track_popup(PopupKind::Xdg(surface));
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|s| {
            s.geometry = positioner.get_geometry();
            s.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }

    /// 앱이 타이틀바 드래그로 창 이동을 요청
    fn move_request(&mut self, surface: ToplevelSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let seat = Seat::<Self>::from_resource(&seat).unwrap();
        let pointer = seat.get_pointer().unwrap();
        if !pointer.has_grab(serial) {
            return;
        }
        let Some(start_data) = pointer.grab_start_data() else { return };
        let Some(window) = self.window_for_surface(surface.wl_surface()) else { return };
        let initial_window_location = self.space.element_location(&window).unwrap();
        pointer.set_grab(self, MoveSurfaceGrab { start_data, window, initial_window_location }, serial, Focus::Clear);
    }

    /// 앱이 직접 그린 타이틀바(CSD)의 최대화/최소화 버튼
    fn maximize_request(&mut self, surface: ToplevelSurface) {
        self.with_window(&surface, |s, w| if !is_maximized(w) { s.toggle_maximize(w) });
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        self.with_window(&surface, |s, w| if is_maximized(w) { s.toggle_maximize(w) });
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        self.with_window(&surface, |s, w| s.minimize(w));
    }

    // TODO: resize_request (창 크기 조절), fullscreen 요청

    fn grab(&mut self, _: PopupSurface, _: wl_seat::WlSeat, _: Serial) {}
}

delegate_xdg_shell!(Seon);

impl Seon {
    /// xdg 표면 커밋 처리: 첫 커밋에 초기 configure 전송
    pub fn xdg_commit(&mut self, surface: &WlSurface) {
        if let Some(window) = self.window_for_surface(surface) {
            let sent = with_states(surface, |s| {
                s.data_map.get::<XdgToplevelSurfaceData>().unwrap().lock().unwrap().initial_configure_sent
            });
            if !sent {
                // 첫 커밋: 초기 configure 전송 + 새 창에 포커스
                window.toplevel().unwrap().send_configure();
                // 서버측 타이틀바가 붙으면 그만큼 아래로 (바 밑으로 숨지 않게)
                if let Some(loc) = self.space.element_location(&window) {
                    self.space.map_element(window.clone(), loc + Point::from((0, decorations::height(&window))), false);
                }
                self.focus_window(&window, SERIAL_COUNTER.next_serial());
            }
        }

        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface) {
            if !popup.is_initial_configure_sent() {
                popup.send_configure().expect("initial configure failed");
            }
        }
    }

    fn with_window(&mut self, surface: &ToplevelSurface, f: impl FnOnce(&mut Self, &Window)) {
        if let Some(w) = self.window_for_surface(surface.wl_surface()) {
            f(self, &w);
        }
    }

    /// 팝업(메뉴 등)이 화면 밖으로 나가지 않게 위치 보정
    fn unconstrain_popup(&self, popup: &PopupSurface) {
        let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else { return };
        let Some(window) = self.window_for_surface(&root) else { return };
        let output = self.space.outputs().next().unwrap();

        let mut target = self.space.output_geometry(output).unwrap();
        target.loc -= get_popup_toplevel_coords(&PopupKind::Xdg(popup.clone()));
        target.loc -= self.space.element_geometry(&window).unwrap().loc;

        popup.with_pending_state(|s| s.geometry = s.positioner.get_unconstrained_geometry(target));
    }
}
