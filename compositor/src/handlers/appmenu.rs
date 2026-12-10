//! KDE appmenu 프로토콜: 앱이 "내 메뉴(com.canonical.dbusmenu)는 이 D-Bus 주소에 있음"을 알려준다.
//! Qt/KDE 앱 등이 사용. 주소는 표면에 저장해두고 포커스 정보와 함께 패널로 전달.

use seon_ipc::{MenuAddress, MenuKind};
use smithay::reexports::wayland_server::{
    protocol::wl_surface::WlSurface, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New,
};
use wayland_protocols_plasma::appmenu::server::{
    org_kde_kwin_appmenu::{self, OrgKdeKwinAppmenu},
    org_kde_kwin_appmenu_manager::{self, OrgKdeKwinAppmenuManager},
};

use crate::{ipc::set_menu_address, Seon};

pub fn init(dh: &DisplayHandle) {
    dh.create_global::<Seon, OrgKdeKwinAppmenuManager, _>(2, ());
}

impl GlobalDispatch<OrgKdeKwinAppmenuManager, ()> for Seon {
    fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, new: New<OrgKdeKwinAppmenuManager>, _: &(), init: &mut DataInit<'_, Self>) {
        init.init(new, ());
    }
}

impl Dispatch<OrgKdeKwinAppmenuManager, ()> for Seon {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &OrgKdeKwinAppmenuManager,
        req: org_kde_kwin_appmenu_manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let org_kde_kwin_appmenu_manager::Request::Create { id, surface } = req {
            init.init(id, surface);
        }
    }
}

impl Dispatch<OrgKdeKwinAppmenu, WlSurface> for Seon {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &OrgKdeKwinAppmenu,
        req: org_kde_kwin_appmenu::Request,
        surface: &WlSurface,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let address = match req {
            org_kde_kwin_appmenu::Request::SetAddress { service_name, object_path } => {
                Some(MenuAddress { kind: MenuKind::Dbusmenu, service: service_name, path: object_path, app_path: String::new(), window_path: String::new() })
            }
            _ => None, // release
        };
        set_menu_address(state, surface, address);
    }
}
