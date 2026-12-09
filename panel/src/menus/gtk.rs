//! org.gtk.Menus (GTK3/4 앱)
//!
//! 메뉴는 (group, menu) 번호로 나뉘어 있고, 최상위 메뉴바는 (0, 0).
//! 항목의 ":section" 은 다른 메뉴를 그 자리에 펼쳐 넣으라는 뜻.

use std::collections::{HashMap, HashSet, VecDeque};

use seon_ipc::MenuAddress;
use zbus::zvariant::OwnedValue;

use super::{strip_mnemonic, Item};

type Attrs = HashMap<String, OwnedValue>;

pub async fn load(conn: &zbus::Connection, addr: &MenuAddress) -> zbus::Result<Vec<Item>> {
    let proxy = zbus::Proxy::new(conn, addr.service.as_str(), addr.path.as_str(), "org.gtk.Menus").await?;
    let mut menus: HashMap<(u32, u32), Vec<Attrs>> = HashMap::new();
    let mut groups = HashSet::new();
    let mut labels = vec![];
    let mut queue = VecDeque::from([(0u32, 0u32)]);

    // 섹션을 만나면 그 자리에 펼친다 (순서 유지)
    while let Some((group, menu)) = queue.pop_front() {
        if groups.insert(group) {
            let reply: Vec<(u32, u32, Vec<Attrs>)> = proxy.call("Start", &(vec![group],)).await?;
            menus.extend(reply.into_iter().map(|(g, m, items)| ((g, m), items)));
        }
        let mut sections = vec![];
        for item in menus.get(&(group, menu)).into_iter().flatten() {
            if let Some(section) = item.get(":section").and_then(|v| <(u32, u32)>::try_from(v.try_clone().ok()?).ok()) {
                sections.push(section);
            } else if let Some(label) = item.get("label").and_then(|v| String::try_from(v.try_clone().ok()?).ok()) {
                labels.push(label);
            }
        }
        sections.into_iter().rev().for_each(|s| queue.push_front(s));
    }

    let _: () = proxy.call("End", &(groups.into_iter().collect::<Vec<_>>(),)).await?;
    Ok(labels.into_iter().enumerate().map(|(i, l)| Item { id: i as i32, label: strip_mnemonic(&l) }).collect())
}
