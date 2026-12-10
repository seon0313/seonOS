//! gtk_shell1 프로토콜: GTK3/4 앱이 메뉴바(org.gtk.Menus)의 D-Bus 주소를 알려준다.
//! 반대로 컴포지터는 "메뉴바는 패널이 띄운다"(global_menu_bar)를 알려서 앱이 창 안 메뉴바를 숨기게 한다.
//! 프로토콜 정의는 GTK 소스의 gdk/wayland/protocol/gtk-shell.xml 을 그대로 가져옴.

use seon_ipc::{MenuAddress, MenuKind};
use smithay::reexports::wayland_server::{
    protocol::wl_surface::WlSurface, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

use crate::{ipc::set_menu_address, Seon};

#[allow(non_upper_case_globals, non_camel_case_types, unused, clippy::all)]
mod protocol {
    use wayland_server;
    use wayland_server::protocol::*;
    pub mod __interfaces {
        use wayland_server::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/gtk-shell.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_server_code!("protocols/gtk-shell.xml");
}

use protocol::{gtk_shell1, gtk_surface1};

pub use gtk_shell1::GtkShell1;

pub fn init(dh: &DisplayHandle) {
    dh.create_global::<Seon, gtk_shell1::GtkShell1, _>(5, ());
}

impl GlobalDispatch<gtk_shell1::GtkShell1, ()> for Seon {
    fn bind(state: &mut Self, _: &DisplayHandle, _: &Client, new: New<gtk_shell1::GtkShell1>, _: &(), init: &mut DataInit<'_, Self>) {
        let shell = init.init(new, ());
        shell.capabilities(state.gtk_capabilities());
        state.gtk_shells.push(shell);
    }
}

impl Seon {
    fn gtk_capabilities(&self) -> u32 {
        if self.ipc.menu_shown() { gtk_shell1::Capability::GlobalMenuBar as u32 } else { 0 }
    }

    /// 패널이 연결되거나 끊길 때 호출. GTK 앱이 창 안 메뉴바를 숨기거나 다시 보여준다
    pub fn update_gtk_capabilities(&mut self) {
        let caps = self.gtk_capabilities();
        self.gtk_shells.retain(|s| s.is_alive());
        self.gtk_shells.iter().for_each(|s| s.capabilities(caps));
    }
}

impl Dispatch<gtk_shell1::GtkShell1, ()> for Seon {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &gtk_shell1::GtkShell1,
        req: gtk_shell1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let gtk_shell1::Request::GetGtkSurface { gtk_surface, surface } = req {
            init.init(gtk_surface, surface);
        }
    }
}

impl Dispatch<gtk_surface1::GtkSurface1, WlSurface> for Seon {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &gtk_surface1::GtkSurface1,
        req: gtk_surface1::Request,
        surface: &WlSurface,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        // 나머지 요청(modal, present 등)은 무시
        if let gtk_surface1::Request::SetDbusProperties {
            menubar_path: Some(path),
            unique_bus_name: Some(service),
            application_object_path,
            window_object_path,
            ..
        } = req
        {
            let (app_path, window_path) = (application_object_path.unwrap_or_default(), window_object_path.unwrap_or_default());
            set_menu_address(state, surface, Some(MenuAddress { kind: MenuKind::Gtk, service, path, app_path, window_path }));
        }
    }
}
