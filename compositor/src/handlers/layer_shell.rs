//! wlr-layer-shell: 상태바, 독, 런처(Cmd+Space), 알림, 배경화면을 위한 프로토콜.
//! 이 프로토콜 덕분에 셸 UI 를 컴포지터와 분리된 별도 프로그램으로 만들 수 있다.

use smithay::{
    delegate_layer_shell,
    desktop::{layer_map_for_output, LayerSurface, WindowSurfaceType},
    output::Output,
    reexports::wayland_server::{
        protocol::{wl_output::WlOutput, wl_surface::WlSurface},
        Resource,
    },
    utils::SERIAL_COUNTER,
    wayland::{
        compositor::with_states,
        shell::wlr_layer::{
            KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData, WlrLayerShellHandler,
            WlrLayerShellState,
        },
    },
};

use crate::{render::plate::fade, Seon};

impl WlrLayerShellHandler for Seon {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    fn new_layer_surface(&mut self, surface: WlrLayerSurface, output: Option<WlOutput>, _: Layer, namespace: String) {
        let output = output
            .as_ref()
            .and_then(Output::from_resource)
            .unwrap_or_else(|| self.space.outputs().next().unwrap().clone());
        layer_map_for_output(&output).map_layer(&LayerSurface::new(surface, namespace)).unwrap();
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        for output in self.space.outputs() {
            let mut map = layer_map_for_output(output);
            let layer = map.layers().find(|l| l.layer_surface() == &surface).cloned();
            if let Some(layer) = layer {
                map.unmap_layer(&layer);
            }
        }
        self.launcher &= self.dock().is_some();
        self.redraw();
        // 메뉴가 닫히면 이전 창으로 포커스 복귀 (포커스를 가졌던 레이어일 때만)
        let focus = self.seat.get_keyboard().unwrap().current_focus();
        if focus.is_none_or(|f| &f == surface.wl_surface() || !f.is_alive()) {
            self.focus_top_window();
        }
    }
}

delegate_layer_shell!(Seon);

impl Seon {
    pub fn layer_commit(&mut self, surface: &WlSurface) {
        let Some(output) = self.space.outputs().find(|o| {
            layer_map_for_output(o).layer_for_surface(surface, WindowSurfaceType::TOPLEVEL).is_some()
        }) else {
            return;
        };
        let output = output.clone();
        let output = &output;

        let mut map = layer_map_for_output(output);
        let changed = map.arrange();
        let layer = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL).unwrap().clone();
        drop(map);
        // 앱이 이 프레임에 맞춰 보낸 판 모양 (독 확대, 제어센터 화면 바꾸기)
        self.read_ipc();
        if let Some(shape) = self.next_shapes.remove(layer.namespace()) {
            self.shapes.insert(layer.namespace().into(), shape);
        }
        if changed {
            self.fit_windows_to_work_area();
        }

        let sent = with_states(surface, |s| {
            s.data_map.get::<LayerSurfaceData>().unwrap().lock().unwrap().initial_configure_sent
        });
        if !sent {
            layer.layer_surface().send_configure();
            return;
        }

        // 런처처럼 키보드 독점을 요청한 표면에 포커스 (닫히는 중이면 말고)
        if fade(&layer).borrow().hidden {
            return;
        }
        if layer.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive {
            let keyboard = self.seat.get_keyboard().unwrap();
            if keyboard.current_focus().as_ref() != Some(surface) {
                self.set_keyboard_focus(Some(surface.clone()), SERIAL_COUNTER.next_serial());
            }
        }
    }
    /// 셸 UI 가 레이어를 없애기 전에: 사라지는 애니메이션 (render/plate.rs). 도중에 되돌릴 수 있다
    pub fn set_layer_hidden(&mut self, namespace: &str, hidden: bool) {
        let layers: Vec<LayerSurface> = self.space.outputs().flat_map(|o| layer_map_for_output(o).layers().cloned().collect::<Vec<_>>()).collect();
        for layer in layers.iter().filter(|l| l.namespace() == namespace) {
            fade(layer).borrow_mut().hidden = hidden;
            let keyboard = self.seat.get_keyboard().unwrap();
            let focused = keyboard.current_focus().as_ref() == Some(layer.wl_surface());
            if hidden && focused {
                self.focus_top_window();
            } else if !hidden && !focused && layer.can_receive_keyboard_focus() {
                self.set_keyboard_focus(Some(layer.wl_surface().clone()), SERIAL_COUNTER.next_serial());
            }
        }
        self.redraw();
    }
}
