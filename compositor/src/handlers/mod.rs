//! Wayland 프로토콜 핸들러. 프로토콜 하나 = 파일 하나.
//!
//!   compositor  - wl_compositor, wl_shm (표면/버퍼 기본)
//!   xdg_shell   - 일반 앱 창 (최대화/최소화 요청 포함)
//!   decoration  - 타이틀바를 서버(컴포지터)가 그리도록 협상
//!   layer_shell - 바/독/런처/배경화면 같은 "셸 UI" 표면
//!   appmenu     - Qt/KDE 앱 메뉴(파일, 편집...)의 D-Bus 주소
//!   gtk_shell   - GTK 앱 메뉴의 D-Bus 주소
//!   scale       - HiDPI 배율 알림
//!   text_input  - 글자 입력기(한글)와 앱의 입력 칸 잇기
//!   (이 파일)   - seat(입력), data_device(클립보드), output, viewporter(HiDPI 스케일)

pub mod appmenu;
mod compositor;
mod decoration;
pub mod gtk_shell;
mod scale;
mod layer_shell;
pub mod text_input;
mod xdg_shell;

use std::{io::Write, os::fd::OwnedFd, sync::Arc};

use smithay::{
    delegate_data_device, delegate_output, delegate_seat, delegate_viewporter,
    input::{pointer::CursorImageStatus, Seat, SeatHandler, SeatState},
    reexports::wayland_server::{protocol::wl_surface::WlSurface, Resource},
    wayland::{
        output::OutputHandler,
        selection::{
            data_device::{set_data_device_focus, set_data_device_selection, ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler},
            SelectionHandler, SelectionTarget,
        },
    },
};

use crate::Seon;

impl SeatHandler for Seon {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _: &Seat<Self>, image: CursorImageStatus) {
        self.set_cursor(image);
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let client = focused.and_then(|s| self.display_handle.get_client(s.id()).ok());
        set_data_device_focus(&self.display_handle, seat, client);
        self.broadcast_focus(focused);
    }
}

impl SelectionHandler for Seon {
    /// 컴포지터가 클립보드에 넣어 둔 글
    type SelectionUserData = Arc<str>;

    fn send_selection(&mut self, _: SelectionTarget, _: String, fd: OwnedFd, _: Seat<Self>, text: &Arc<str>) {
        let text = text.clone();
        // 받는 앱이 느려도 화면이 멈추지 않게
        std::thread::spawn(move || {
            let _ = std::fs::File::from(fd).write_all(text.as_bytes());
        });
    }
}

impl Seon {
    pub fn copy(&mut self, text: String) {
        let types = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"].map(Into::into).into();
        set_data_device_selection(&self.display_handle, &self.seat, types, text.into());
    }
}

impl DataDeviceHandler for Seon {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for Seon {}
impl ServerDndGrabHandler for Seon {}
impl OutputHandler for Seon {}

delegate_seat!(Seon);
delegate_data_device!(Seon);
delegate_output!(Seon);
delegate_viewporter!(Seon);
