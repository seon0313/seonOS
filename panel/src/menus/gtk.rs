//! org.gtk.Menus (GTK3/4 앱)
//!
//! 메뉴는 (group, menu) 번호로 나뉘어 있고, 최상위 메뉴바는 (0, 0).
//! 항목의 ":section" 은 다른 메뉴를 그 자리에 펼쳐 넣으라는 뜻, ":submenu" 는 하위 메뉴.
//! 누르면 org.gtk.Actions 의 Activate("quit") — "app." 은 앱 경로, "win." 은 창 경로로.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use seon_ipc::MenuAddress;
use zbus::zvariant::{OwnedValue, Value};

use super::{shortcut, strip_mnemonic, Action, Entry, Key, Top};

type Attrs = HashMap<String, OwnedValue>;

fn get<T: TryFrom<OwnedValue>>(attrs: &Attrs, key: &str) -> Option<T> {
    T::try_from(attrs.get(key)?.try_clone().ok()?).ok()
}

/// (group, menu) 메뉴를 섹션까지 펼쳐 읽는다. 섹션 사이에는 None (구분선 자리)
async fn read(conn: &zbus::Connection, addr: &MenuAddress, root: (u32, u32)) -> zbus::Result<Vec<Option<Attrs>>> {
    let proxy = zbus::Proxy::new(conn, addr.service.as_str(), addr.path.as_str(), "org.gtk.Menus").await?;
    let mut menus: HashMap<(u32, u32), Vec<Attrs>> = HashMap::new();
    let mut groups = HashSet::new();
    let mut out = vec![];
    // (메뉴, 섹션인가) 를 순서대로 펼친다
    let mut stack = vec![(root, false)];
    while let Some(((group, menu), is_section)) = stack.pop() {
        if groups.insert(group) {
            let reply: Vec<(u32, u32, Vec<Attrs>)> = proxy.call("Start", &(vec![group],)).await?;
            menus.extend(reply.into_iter().map(|(g, m, items)| ((g, m), items)));
        }
        if is_section && !out.is_empty() {
            out.push(None);
        }
        let mut sections = vec![];
        for item in menus.get(&(group, menu)).into_iter().flatten() {
            match get::<(u32, u32)>(item, ":section") {
                Some(section) => sections.push((section, true)),
                None => out.push(Some(item.iter().filter_map(|(k, v)| Some((k.clone(), v.try_clone().ok()?))).collect())),
            }
        }
        stack.extend(sections.into_iter().rev());
    }
    let _: () = proxy.call("End", &(groups.into_iter().collect::<Vec<_>>(),)).await?;
    Ok(out)
}

pub async fn top_level(conn: &zbus::Connection, addr: &MenuAddress) -> zbus::Result<Vec<Top>> {
    Ok(read(conn, addr, (0, 0))
        .await?
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let (group, menu) = get::<(u32, u32)>(&a, ":submenu")?;
            Some(Top { label: strip_mnemonic(&get::<String>(&a, "label")?), key: Key::Gtk(group, menu) })
        })
        .collect())
}

pub async fn open(conn: &zbus::Connection, addr: &MenuAddress, root: (u32, u32)) -> zbus::Result<Vec<Entry>> {
    Ok(read(conn, addr, root)
        .await?
        .into_iter()
        .map(|item| {
            let Some(a) = item else { return Entry::Separator };
            let mut label = strip_mnemonic(&get::<String>(&a, "label").unwrap_or_default());
            let submenu = a.contains_key(":submenu");
            if submenu {
                label.push_str("  ›"); // 하위 메뉴는 아직 펼치지 않음
            }
            let keys = get::<String>(&a, "accel").map(|s| accel(&s)).unwrap_or_default();
            let target = a.get("target").and_then(|v| v.try_clone().ok()).map(Arc::new);
            let action = get::<String>(&a, "action").filter(|_| !submenu).map(|name| Action::Gtk(name, target));
            Entry::Item(label, keys, action)
        })
        .collect())
}

/// "<Control><Shift>s" → "Ctrl+Shift+S"
fn accel(s: &str) -> String {
    let mods: Vec<&str> = s.split('>').filter_map(|p| p.strip_prefix('<')).collect();
    shortcut(mods, s.rsplit('>').next().unwrap_or(s))
}

pub async fn activate(conn: &zbus::Connection, addr: &MenuAddress, name: &str, target: Option<Arc<OwnedValue>>) -> zbus::Result<()> {
    let (path, action) = match name.split_once('.') {
        Some(("app", a)) => (&addr.app_path, a),
        Some(("win", a)) => (&addr.window_path, a),
        _ => return Ok(()),
    };
    if path.is_empty() {
        return Ok(());
    }
    let params: Vec<Value> = target.iter().filter_map(|t| Value::try_from(t.as_ref()).ok()).collect();
    let platform: HashMap<&str, Value> = HashMap::new();
    conn.call_method(Some(addr.service.as_str()), path.as_str(), Some("org.gtk.Actions"), "Activate", &(action, params, platform)).await.map(|_| ())
}

#[test]
fn accels() {
    assert_eq!(accel("<Control><Shift>s"), "Ctrl+Shift+S");
    assert_eq!(accel("<Primary>q"), "Ctrl+Q");
}
