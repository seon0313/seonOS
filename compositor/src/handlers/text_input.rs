//! 글자 입력기(한글). 앱의 입력 칸(text-input-v3)과 입력기 프로그램(input-method-v2)을 이어 준다.
//!
//!   키 → 입력기 → 조합 중인 글자, 정해진 글자 → 앱
//!            └──→ 입력기가 안 쓰는 키(virtual-keyboard-v1) → 앱
//!
//! 이어 주는 일은 smithay 가 하고, 여기서는
//!   - 입력기가 띄우는 창(한자 후보 등)의 자리를 정하고
//!   - 글자의 순서가 바뀌지 않게 한다 (`Relay`)
//!
//! 기본 입력기는 ime/ (seon-ime). 단축키는 입력기보다 먼저 컴포지터가 받는다 (input.rs).

use std::collections::HashMap;

use smithay::{
    delegate_virtual_keyboard_manager,
    desktop::{PopupKind, PopupManager},
    reexports::{
        wayland_protocols::wp::text_input::zv3::server::{
            zwp_text_input_manager_v3::ZwpTextInputManagerV3,
            zwp_text_input_v3::{self, ZwpTextInputV3},
        },
        wayland_protocols_misc::zwp_input_method_v2::server::{
            zwp_input_method_keyboard_grab_v2::ZwpInputMethodKeyboardGrabV2,
            zwp_input_method_manager_v2::ZwpInputMethodManagerV2,
            zwp_input_method_v2::{self, ZwpInputMethodV2},
            zwp_input_popup_surface_v2::ZwpInputPopupSurfaceV2,
        },
        wayland_server::{backend::{ClientId, ObjectId}, protocol::wl_surface::WlSurface, Client, DataInit, Dispatch, DisplayHandle, Resource},
    },
    utils::{Logical, Rectangle, Serial},
    wayland::{
        input_method::{
            InputMethodHandler, InputMethodKeyboardUserData, InputMethodManagerGlobalData, InputMethodManagerState, InputMethodPopupSurfaceUserData,
            InputMethodUserData, PopupSurface,
        },
        text_input::{TextInputManagerState, TextInputSeat, TextInputUserData},
    },
};
use seon_config::INPUT_METHOD;
use wayland_server::{delegate_dispatch, delegate_global_dispatch};

use crate::Seon;

impl InputMethodHandler for Seon {
    fn new_popup(&mut self, surface: PopupSurface) {
        if let Err(e) = self.popups.track_popup(PopupKind::from(surface)) {
            tracing::warn!("input method popup: {e}");
        }
        self.redraw();
    }

    fn popup_repositioned(&mut self, _: PopupSurface) {
        self.redraw();
    }

    fn dismiss_popup(&mut self, surface: PopupSurface) {
        if let Some(parent) = surface.get_parent().map(|p| p.surface.clone()) {
            let _ = PopupManager::dismiss_popup(&parent, &PopupKind::from(surface));
        }
        self.redraw();
    }

    fn parent_geometry(&self, parent: &WlSurface) -> Rectangle<i32, Logical> {
        self.window_for_surface(parent).map(|w| w.geometry()).unwrap_or_default()
    }
}

/// 앱은 자기가 보낸 상태(커서 자리 등)의 개수와 다른 번호가 붙은 글자는 미뤄 두기도 한다 (foot).
/// 앱의 말과 입력기의 말이 길에서 엇갈리면 번호가 하나 어긋나고, 그러면 `요` 다음에 친 빈칸이 `요` 보다 먼저 들어간다.
/// 그래서 엇갈렸을 때의 번호와 지금 번호로 두 번 알린다: 어느 쪽이든 맞는 것 하나가 바로 들어가고, 나머지는 바뀌는 게 없다.
#[derive(Default)]
pub struct Relay {
    /// 입력 칸마다 받은 commit 의 수 (= 다음 done 의 번호)
    commits: HashMap<ObjectId, u32>,
    /// 이번 commit 으로 알릴 조합 중인 글자와 커서 범위
    preedit: Option<(String, i32, i32)>,
    /// 지금 앱에 보이는 조합 중인 글자
    shown: String,
    method: Option<ZwpInputMethodV2>,
}

impl Relay {
    fn done(&self, input: &ZwpTextInputV3, preedit: Option<(String, i32, i32)>) {
        let now = self.commits.get(&input.id()).copied().unwrap_or(0);
        input.done(now.wrapping_add(1));
        if let Some((text, begin, end)) = preedit {
            input.preedit_string(Some(text), begin, end);
        }
        input.done(now);
    }
}

impl Seon {
    /// 다른 곳을 누르거나 다른 창으로 가기 직전: 조합 중이던 글자를 그 자리에 정해 둔다 (안 그러면 사라진다).
    /// 입력기마다 스스로 정하는 때가 달라서 함께 든 입력기(seon-ime)일 때만
    pub fn finish_composing(&mut self) {
        let relay = &mut self.relay;
        let text = std::mem::take(&mut relay.shown);
        let Some(method) = relay.method.as_ref().filter(|_| !text.is_empty() && self.settings.input_method == INPUT_METHOD) else { return };
        self.seat.text_input().with_active_text_input(|input, _| {
            input.commit_string(Some(text.clone()));
            input.preedit_string(None, 0, 0);
            relay.done(input, None);
        });
        // 다시 켜졌다고 알리면 입력기는 새로 시작한다
        method.activate();
        method.done();
    }

    pub fn set_keyboard_focus(&mut self, surface: Option<WlSurface>, serial: Serial) {
        // 확인 창에 답할 때까지 키보드는 그 창의 것 (그 사이 새 창이 열려도)
        if self.ask().is_some_and(|a| surface.as_ref() != Some(a.wl_surface())) {
            return;
        }
        let keyboard = self.seat.get_keyboard().unwrap();
        if keyboard.current_focus() != surface {
            self.finish_composing();
        }
        // 다른 곳으로 가면 런처는 닫힌다
        if self.launcher && surface != self.dock().map(|l| l.wl_surface().clone()) {
            self.launcher = false;
            self.broadcast_launcher();
        }
        keyboard.set_focus(self, surface, serial);
    }
}

type Method = InputMethodUserData<Seon>;

impl Dispatch<ZwpInputMethodV2, Method> for Seon {
    fn request(
        state: &mut Self,
        client: &Client,
        method: &ZwpInputMethodV2,
        request: zwp_input_method_v2::Request,
        data: &Method,
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            // smithay 에 맡기면 입력기의 번호가 조금만 늦어도 앱이 무시할 번호를 붙인다
            zwp_input_method_v2::Request::Commit { .. } => {
                let preedit = state.relay.preedit.take();
                state.relay.shown = preedit.as_ref().map(|p| p.0.clone()).unwrap_or_default();
                state.relay.method = Some(method.clone());
                state.seat.text_input().with_active_text_input(|input, _| state.relay.done(input, preedit.clone()));
                return;
            }
            zwp_input_method_v2::Request::SetPreeditString { ref text, cursor_begin, cursor_end } => {
                state.relay.preedit = Some((text.clone(), cursor_begin, cursor_end));
            }
            _ => {}
        }
        <InputMethodManagerState as Dispatch<ZwpInputMethodV2, Method, Self>>::request(state, client, method, request, data, dh, init);
    }

    fn destroyed(state: &mut Self, client: ClientId, method: &ZwpInputMethodV2, data: &Method) {
        state.relay.method = None;
        state.relay.shown.clear();
        <InputMethodManagerState as Dispatch<ZwpInputMethodV2, Method, Self>>::destroyed(state, client, method, data);
    }
}

impl Dispatch<ZwpTextInputV3, TextInputUserData> for Seon {
    fn request(
        state: &mut Self,
        client: &Client,
        input: &ZwpTextInputV3,
        request: zwp_text_input_v3::Request,
        data: &TextInputUserData,
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zwp_text_input_v3::Request::Commit = request {
            let n = state.relay.commits.entry(input.id()).or_default();
            *n = n.wrapping_add(1);
        }
        <TextInputManagerState as Dispatch<ZwpTextInputV3, TextInputUserData, Self>>::request(state, client, input, request, data, dh, init);
    }

    fn destroyed(state: &mut Self, client: ClientId, input: &ZwpTextInputV3, data: &TextInputUserData) {
        state.relay.commits.remove(&input.id());
        <TextInputManagerState as Dispatch<ZwpTextInputV3, TextInputUserData, Self>>::destroyed(state, client, input, data);
    }
}

delegate_global_dispatch!(Seon: [ZwpTextInputManagerV3: ()] => TextInputManagerState);
delegate_dispatch!(Seon: [ZwpTextInputManagerV3: ()] => TextInputManagerState);
delegate_global_dispatch!(Seon: [ZwpInputMethodManagerV2: InputMethodManagerGlobalData] => InputMethodManagerState);
delegate_dispatch!(Seon: [ZwpInputMethodManagerV2: ()] => InputMethodManagerState);
delegate_dispatch!(Seon: [ZwpInputMethodKeyboardGrabV2: InputMethodKeyboardUserData<Self>] => InputMethodManagerState);
delegate_dispatch!(Seon: [ZwpInputPopupSurfaceV2: InputMethodPopupSurfaceUserData] => InputMethodManagerState);
delegate_virtual_keyboard_manager!(Seon);
