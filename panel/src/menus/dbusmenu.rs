//! com.canonical.dbusmenu (KDE/Qt 앱). 항목마다 번호(id)가 있고, 누르면 Event(id, "clicked").

use std::collections::HashMap;

use seon_ipc::MenuAddress;
use zbus::zvariant::{OwnedValue, Value};

use super::{shortcut, strip_mnemonic, Action, Entry, Key, Top};

type Props = HashMap<String, OwnedValue>;
type Node = (i32, Props, Vec<OwnedValue>);

const IFACE: &str = "com.canonical.dbusmenu";

async fn layout(conn: &zbus::Connection, addr: &MenuAddress, parent: i32) -> zbus::Result<Vec<(i32, Props)>> {
    let props = vec!["label", "visible", "enabled", "type", "shortcut", "children-display"];
    let reply = conn.call_method(Some(addr.service.as_str()), addr.path.as_str(), Some(IFACE), "GetLayout", &(parent, 1i32, props)).await?;
    let (_revision, (_id, _props, children)): (u32, Node) = reply.body().deserialize()?;
    Ok(children
        .into_iter()
        .filter_map(|c| Node::try_from(c).ok())
        .map(|(id, props, _)| (id, props))
        .filter(|(_, p)| get::<bool>(p, "visible").unwrap_or(true))
        .collect())
}

fn get<T: TryFrom<OwnedValue>>(props: &Props, key: &str) -> Option<T> {
    T::try_from(props.get(key)?.try_clone().ok()?).ok()
}

pub async fn top_level(conn: &zbus::Connection, addr: &MenuAddress) -> zbus::Result<Vec<Top>> {
    Ok(layout(conn, addr, 0)
        .await?
        .into_iter()
        .filter_map(|(id, p)| Some(Top { label: strip_mnemonic(&get::<String>(&p, "label")?), key: Key::Dbusmenu(id) }))
        .collect())
}

pub async fn open(conn: &zbus::Connection, addr: &MenuAddress, id: i32) -> zbus::Result<Vec<Entry>> {
    // Qt 앱은 열기 직전에 알려줘야 내용을 채운다 (실패해도 무시)
    let _ = conn.call_method(Some(addr.service.as_str()), addr.path.as_str(), Some(IFACE), "AboutToShow", &(id,)).await;
    Ok(layout(conn, addr, id)
        .await?
        .into_iter()
        .map(|(id, p)| {
            if get::<String>(&p, "type").as_deref() == Some("separator") {
                return Entry::Separator;
            }
            let mut label = strip_mnemonic(&get::<String>(&p, "label").unwrap_or_default());
            let submenu = get::<String>(&p, "children-display").as_deref() == Some("submenu");
            if submenu {
                label.push_str("  ›"); // 하위 메뉴는 아직 펼치지 않음
            }
            let keys = get::<Vec<Vec<String>>>(&p, "shortcut").and_then(|s| s.into_iter().next()).unwrap_or_default();
            let keys = match keys.split_last() {
                Some((key, mods)) => shortcut(mods.iter().map(String::as_str), key),
                None => String::new(),
            };
            let enabled = get::<bool>(&p, "enabled").unwrap_or(true) && !submenu;
            Entry::Item(label, keys, enabled.then_some(Action::Dbusmenu(id)))
        })
        .collect())
}

pub async fn activate(conn: &zbus::Connection, addr: &MenuAddress, id: i32) -> zbus::Result<()> {
    let body = (id, "clicked", Value::from(0i32), 0u32);
    conn.call_method(Some(addr.service.as_str()), addr.path.as_str(), Some(IFACE), "Event", &body).await.map(|_| ())
}
