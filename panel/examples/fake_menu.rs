//! 앱 메뉴 시험용 가짜 앱: com.canonical.dbusmenu 로 "파일 / 편집" 메뉴를 내보낸다.
//!   cargo run -p seon-panel --example fake_menu
//! 출력된 줄을 패널의 SEON_TEST_FOCUS 로 주면 패널이 이 메뉴를 띄운다.

use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Value};

type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

/// (id, 이름, 단축키, 하위 항목). 이름 "-" = 구분선
const MENU: &[(i32, &str, &[&str], &[(i32, &str, &[&str])])] = &[
    (1, "_파일", &[], &[(10, "새 창", &["Control", "N"]), (11, "열기…", &["Control", "O"]), (12, "-", &[]), (13, "닫기", &["Control", "W"])]),
    (2, "_편집", &[], &[(20, "실행 취소", &["Control", "Z"]), (21, "다시 실행", &["Control", "Shift", "Z"]), (22, "-", &[]), (23, "복사하기", &["Control", "C"]), (24, "붙여넣기", &["Control", "V"])]),
];

fn node(id: i32, label: &str, keys: &[&str], children: Vec<OwnedValue>) -> Node {
    let mut props: HashMap<String, OwnedValue> = HashMap::new();
    if label == "-" {
        props.insert("type".into(), Value::from("separator").try_into().unwrap());
    } else {
        props.insert("label".into(), Value::from(label).try_into().unwrap());
    }
    if !keys.is_empty() {
        let keys: Vec<Vec<String>> = vec![keys.iter().map(|k| k.to_string()).collect()];
        props.insert("shortcut".into(), Value::from(keys).try_into().unwrap());
    }
    (id, props, children)
}

fn value(n: Node) -> OwnedValue {
    Value::from(n).try_into().unwrap()
}

struct Menu;

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, parent: i32, _depth: i32, _props: Vec<String>) -> (u32, Node) {
        let children = if parent == 0 {
            MENU.iter().map(|(id, label, keys, _)| value(node(*id, label, keys, vec![]))).collect()
        } else {
            let items = MENU.iter().find(|m| m.0 == parent).map(|m| m.3).unwrap_or_default();
            items.iter().map(|(id, label, keys)| value(node(*id, label, keys, vec![]))).collect()
        };
        (1, node(parent, "", &[], children))
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn event(&self, id: i32, event: String, _data: OwnedValue, _time: u32) {
        println!("메뉴 {event}: {id}");
    }
}

fn main() -> zbus::Result<()> {
    let conn = zbus::blocking::connection::Builder::session()?.serve_at("/MenuBar", Menu)?.build()?;
    let service = conn.unique_name().unwrap().to_string();
    println!("focus\\tfake\\t가짜 앱\\tdbusmenu\\t{service}\\t/MenuBar");
    loop {
        std::thread::park();
    }
}
