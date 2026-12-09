//! com.canonical.dbusmenu (KDE/Qt 앱)

use std::collections::HashMap;

use seon_ipc::MenuAddress;
use zbus::zvariant::OwnedValue;

use super::{strip_mnemonic, Item};

type Props = HashMap<String, OwnedValue>;

pub async fn load(conn: &zbus::Connection, addr: &MenuAddress) -> zbus::Result<Vec<Item>> {
    let reply = conn
        .call_method(
            Some(addr.service.as_str()),
            addr.path.as_str(),
            Some("com.canonical.dbusmenu"),
            "GetLayout",
            &(0i32, 1i32, vec!["label", "visible"]), // 루트부터 1단계만
        )
        .await?;
    let (_revision, (_id, _props, children)): (u32, (i32, Props, Vec<OwnedValue>)) = reply.body().deserialize()?;

    Ok(children
        .into_iter()
        .filter_map(|child| {
            let (id, props, _): (i32, Props, Vec<OwnedValue>) = child.try_into().ok()?;
            let visible = props.get("visible").and_then(|v| bool::try_from(v).ok()).unwrap_or(true);
            let label = props.get("label").and_then(|v| String::try_from(v.try_clone().ok()?).ok())?;
            visible.then(|| Item { id, label: strip_mnemonic(&label) })
        })
        .collect())
}
