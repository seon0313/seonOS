//! gtk_shell1 프로토콜: GTK3/4 앱이 메뉴바(org.gtk.Menus)의 D-Bus 주소를 알려준다.
//! 프로토콜 정의는 GTK 소스의 gdk/wayland/protocol/gtk-shell.xml 을 그대로 가져옴.

use seon_ipc::{MenuAddress, MenuKind};
use smithay::reexports::wayland_server::{
    protocol::wl_surface::WlSurface, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New,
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

pub fn init(dh: &DisplayHandle) {
    dh.create_global::<Seon, gtk_shell1::GtkShell1, _>(5, ());
}

impl GlobalDispatch<gtk_shell1::GtkShell1, ()> for Seon {
    fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, new: New<gtk_shell1::GtkShell1>, _: &(), init: &mut DataInit<'_, Self>) {
        init.init(new, ()).capabilities(0);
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
        if let gtk_surface1::Request::SetDbusProperties { menubar_path: Some(path), unique_bus_name: Some(service), .. } = req {
            set_menu_address(state, surface, Some(MenuAddress { kind: MenuKind::Gtk, service, path }));
        }
    }
}
