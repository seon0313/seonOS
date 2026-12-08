//! com.canonical.dbusmenu 읽기: 앱이 내보낸 메뉴의 최상위 항목(파일, 편집, ...)

use std::collections::HashMap;

use seon_ipc::MenuAddress;
use zbus::zvariant::OwnedValue;

#[derive(Debug, Clone)]
pub struct Item {
    pub id: i32,
    pub label: String,
}

type Props = HashMap<String, OwnedValue>;

/// 실패하면 빈 목록 (= 메뉴 표시 안 함)
pub async fn top_level(addr: MenuAddress) -> Vec<Item> {
    load(&addr).await.unwrap_or_default()
}

async fn load(addr: &MenuAddress) -> zbus::Result<Vec<Item>> {
    let conn = zbus::Connection::session().await?;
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

/// "_File" → "File", "__" → "_" (단축키 표시용 밑줄 제거)
fn strip_mnemonic(s: &str) -> String {
    s.replace("__", "\0").replace('_', "").replace('\0', "_")
}
