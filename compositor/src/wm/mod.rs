//! 윈도우 관리 정책: 새 창 배치, 포커스, 닫기, 좌표 → 표면 찾기.
//! 타일링/스냅/워크스페이스 등은 여기에 추가.

mod actions;
mod move_grab;
pub use actions::is_maximized;
pub use move_grab::MoveSurfaceGrab;

use std::time::Duration;

use seon_anim::preset;
use seon_ipc::Curtain;
use smithay::{
    desktop::{layer_map_for_output, LayerMap, LayerSurface, Window, WindowSurfaceType},
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, Serial, SERIAL_COUNTER},
    wayland::shell::wlr_layer::Layer,
};

use crate::{decorations, render::plate::fade, Seon};

/// 바깥을 누르면 닫히는 레이어
const POPUPS: &[&str] = &["seon-menu", "seon-control"];
/// 확인 창 (재시동, 종료, 로그아웃). 답할 때까지 다른 것은 모두 반응하지 않는다
pub const ASK: &str = "seon-ask";

impl Seon {
    /// 새 창이 열렸을 때 위치 결정 (지금은 계단식 배치)
    pub fn place_new_window(&mut self, window: Window) {
        let output = self.space.outputs().next().unwrap();
        // 바/독이 차지한 영역(exclusive zone)을 피해서 배치
        let area = layer_map_for_output(output).non_exclusive_zone();
        let offset = (self.space.elements().count() as i32 % 10) * 32;
        let loc = area.loc + Point::from((offset, offset));

        // 포커스는 첫 커밋 때 준다 (handlers/xdg_shell.rs: xdg_commit)
        self.space.map_element(window, loc, false);
    }

    /// 바/독 영역이 생기거나 바뀌면, 그 밑에 깔린 창을 아래로 밀어냄
    pub fn fit_windows_to_work_area(&mut self) {
        let Some(output) = self.space.outputs().next() else { return };
        let top = layer_map_for_output(output).non_exclusive_zone().loc.y;
        let moves: Vec<_> = (self.space.elements())
            .filter_map(|w| Some((w.clone(), self.space.element_location(w)?)))
            .filter(|(w, loc)| loc.y < top + decorations::height(w))
            .collect();
        for (w, loc) in moves {
            let y = top + decorations::height(&w);
            self.space.map_element(w, (loc.x, y), false);
        }
    }

    /// 창을 맨 앞으로 올리고 키보드 포커스 부여
    pub fn focus_window(&mut self, window: &Window, serial: Serial) {
        self.space.raise_element(window, true);
        let surface = window.toplevel().unwrap().wl_surface().clone();
        self.set_keyboard_focus(Some(surface), serial);
        for w in self.space.elements() {
            w.toplevel().unwrap().send_pending_configure();
        }
    }

    /// 좌표 아래의 창 / 레이어(바, 독 등)에 포커스
    pub fn focus_at(&mut self, pos: Point<f64, Logical>, serial: Serial) {
        if let Some(surface) = self.focusable_layer_at(pos) {
            self.set_keyboard_focus(Some(surface), serial);
            return;
        }
        // 바·독을 눌러도 포커스는 그대로 (앱 메뉴를 누르는 동안 앱이 포커스를 잃지 않게)
        if self.top_layer_at(pos) {
            return;
        }

        match self.space.element_under(pos).map(|(w, _)| w.clone()) {
            Some(window) => self.focus_window(&window, serial),
            None => {
                for w in self.space.elements() {
                    w.set_activated(false);
                    w.toplevel().unwrap().send_pending_configure();
                }
                self.clear_focus();
            }
        }
    }

    /// 좌표 아래에 키보드 입력을 받는 Overlay/Top 레이어(런처, 바 등)가 있으면 반환
    fn focusable_layer_at(&self, pos: Point<f64, Logical>) -> Option<WlSurface> {
        let map = layer_map_for_output(self.space.outputs().next()?);
        [Layer::Overlay, Layer::Top].into_iter().find_map(|layer| {
            self.layer_at(&map, layer, pos)
                .filter(|l| l.can_receive_keyboard_focus())
                .map(|l| l.wl_surface().clone())
        })
    }

    /// 좌표 아래 레이어. 앱이 모양을 알려준 레이어(독, 제어센터)는 보이는 부분만 친다 → 투명한 곳은 아래 창으로
    fn layer_at<'a>(&self, map: &'a LayerMap, layer: Layer, pos: Point<f64, Logical>) -> Option<&'a LayerSurface> {
        map.layers_on(layer).rev().find(|l| {
            let Some(geo) = map.layer_geometry(l).filter(|_| !fade(l).borrow().hidden) else { return false };
            let p = pos - geo.loc.to_f64();
            match self.shapes.get(l.namespace()) {
                Some(shape) => shape.input.iter().any(|r| r.contains(p.x, p.y)),
                None => l.surface_under(p, WindowSurfaceType::ALL).is_some(),
            }
        })
    }

    /// 독 (열려 있으면 런처이기도 하다)
    pub fn dock(&self) -> Option<LayerSurface> {
        let map = layer_map_for_output(self.space.outputs().next()?);
        let dock = map.layers().find(|l| l.namespace() == "seon-dock").cloned();
        dock
    }

    /// 화면 아래 끝에서 상단바까지: 런처가 자랄 수 있는 높이
    pub fn launcher_room(&self) -> f32 {
        let Some(output) = self.space.outputs().next() else { return 0.0 };
        let screen = self.space.output_geometry(output).map_or(0, |g| g.size.h);
        (screen - layer_map_for_output(output).non_exclusive_zone().loc.y) as f32
    }

    /// 런처를 열고 닫는다. 키보드를 바로 옮겨서, 단축키에 이어 친 글자도 놓치지 않는다
    pub fn set_launcher(&mut self, open: bool) {
        let Some(dock) = self.dock().filter(|_| self.launcher != open) else { return };
        self.launcher = open;
        self.broadcast_launcher();
        let surface = dock.wl_surface().clone();
        if open {
            self.set_keyboard_focus(Some(surface), SERIAL_COUNTER.next_serial());
        } else if self.seat.get_keyboard().unwrap().current_focus() == Some(surface) {
            self.focus_top_window();
        }
        self.redraw();
    }

    /// 떠 있는 확인 창 (닫히는 중이면 None)
    pub fn ask(&self) -> Option<LayerSurface> {
        let map = layer_map_for_output(self.space.outputs().next()?);
        let ask = map.layers().find(|l| l.namespace() == ASK && !fade(l).borrow().hidden).cloned();
        ask
    }

    /// 끝나는 화면으로 넘어가거나 되돌아온다. 로그아웃은 다 넘어가면 컴포지터가 끝난다
    pub fn set_curtain(&mut self, curtain: Curtain) {
        // 끝나는 중에는 되돌리지 않는다
        if self.curtain == curtain || self.curtain == Curtain::LogOut {
            return;
        }
        self.curtain = curtain;
        self.set_launcher(false);
        if curtain == Curtain::LogOut {
            let wait = if self.settings.animations { preset::CURTAIN } else { Duration::ZERO };
            let timer = Timer::from_duration(wait);
            let stop = |_, _: &mut (), state: &mut Seon| {
                state.loop_signal.stop();
                TimeoutAction::Drop
            };
            if self.loop_handle.insert_source(timer, stop).is_err() {
                self.loop_signal.stop();
            }
        }
        self.redraw();
    }

    /// 열려 있는 메뉴나 제어센터, 런처 (바깥을 누르면 닫히는 레이어)
    fn popup(&self) -> Option<LayerSurface> {
        if let Some(ask) = self.ask() {
            return Some(ask);
        }
        if self.launcher {
            return self.dock();
        }
        let map = layer_map_for_output(self.space.outputs().next()?);
        let popup = map.layers_on(Layer::Overlay).rev().find(|l| POPUPS.contains(&l.namespace()) && !fade(l).borrow().hidden).cloned();
        popup
    }

    /// 메뉴·제어센터·런처가 열려 있고, 좌표가 그 밖인가 (상단바는 예외: 다른 메뉴로 바로 옮겨 갈 수 있게. 확인 창이 떠 있으면 상단바도 막는다)
    pub fn covered_by_popup(&self, pos: Point<f64, Logical>) -> bool {
        let Some(popup) = self.popup() else { return false };
        let map = layer_map_for_output(self.space.outputs().next().unwrap());
        let hit = [Layer::Overlay, Layer::Top].into_iter().find_map(|l| self.layer_at(&map, l, pos));
        let bar = popup.namespace() != ASK;
        !hit.is_some_and(|l| *l == popup || bar && l.namespace() == "seon-panel")
    }

    /// 키보드 포커스를 창으로 돌려준다 → 메뉴·제어센터는 포커스를 잃으면 스스로 닫는다
    pub fn dismiss_popup(&mut self) {
        // 확인 창은 답을 해야 닫힌다
        if self.ask().is_some() {
            return;
        }
        if self.launcher {
            return self.set_launcher(false);
        }
        if let Some(popup) = self.popup() {
            self.set_layer_hidden(popup.namespace(), true);
        }
    }

    /// 맨 위 창에 포커스 (창이나 런처가 닫혔을 때). 창이 없으면 포커스 해제
    pub fn focus_top_window(&mut self) {
        match self.space.elements().last().cloned() {
            Some(window) => self.focus_window(&window, SERIAL_COUNTER.next_serial()),
            None => self.clear_focus(),
        }
    }

    /// 키보드 포커스 해제. smithay 는 해제 때 focus_changed 를 안 불러서 패널에 직접 알린다
    pub fn clear_focus(&mut self) {
        self.set_keyboard_focus(None, SERIAL_COUNTER.next_serial());
        self.broadcast_focus(None);
    }

    /// 좌표 아래에 Overlay/Top 레이어(바, 독, 런처)가 있는지
    pub fn top_layer_at(&self, pos: Point<f64, Logical>) -> bool {
        let Some(output) = self.space.outputs().next() else { return false };
        let map = layer_map_for_output(output);
        [Layer::Overlay, Layer::Top].into_iter().any(|l| self.layer_at(&map, l, pos).is_some())
    }

    pub fn close_focused(&mut self) {
        if let Some(window) = self.focused_window() {
            window.toplevel().unwrap().send_close();
        }
    }

    pub fn window_for_surface(&self, surface: &WlSurface) -> Option<Window> {
        self.space.elements().find(|w| w.toplevel().unwrap().wl_surface() == surface).cloned()
    }

    /// 좌표 아래 표면 찾기. 순서: Overlay/Top 레이어 → 창 → Bottom/Background 레이어
    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let output = self.space.outputs().next()?;
        let output_loc = self.space.output_geometry(output)?.loc;
        let map = layer_map_for_output(output);

        let layer_hit = |layer| {
            let local = pos - output_loc.to_f64();
            let l = self.layer_at(&map, layer, local)?;
            let geo = map.layer_geometry(l)?;
            l.surface_under(local - geo.loc.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, p)| (s, (p + geo.loc + output_loc).to_f64()))
        };
        let window_hit = || {
            let (w, loc) = self.space.element_under(pos)?;
            w.surface_under(pos - loc.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, p)| (s, (p + loc).to_f64()))
        };

        layer_hit(Layer::Overlay)
            .or_else(|| layer_hit(Layer::Top))
            .or_else(window_hit)
            .or_else(|| layer_hit(Layer::Bottom))
            .or_else(|| layer_hit(Layer::Background))
    }
}
