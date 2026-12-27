//! 열려 있는 창의 app_id → 앱. 창이 여러 개여도 앱은 하나로 센다.

use crate::{installed, Item, Painter, Picture, APPS};

/// 창 하나가 어느 앱인가
#[derive(Clone, Copy, Debug, PartialEq)]
enum Owner<'a> {
    Pinned(usize),
    Item(&'a Item),
    /// 데스크톱 파일이 없는 앱
    Unknown(&'a str),
}

fn owner<'a>(id: &'a str, items: &'a [Item]) -> Owner<'a> {
    if let Some(i) = APPS.iter().position(|a| a.ids.iter().any(|x| x.eq_ignore_ascii_case(id))) {
        return Owner::Pinned(i);
    }
    let same = |i: &&Item| !i.page && i.id.eq_ignore_ascii_case(id);
    // app_id 를 실행 파일 이름으로 쓰는 앱도 있다
    let by_run = |i: &&Item| !i.page && i.run.len() == 1 && i.run[0].rsplit('/').next().is_some_and(|b| b.eq_ignore_ascii_case(id));
    items.iter().find(same).or_else(|| items.iter().find(by_run)).map_or(Owner::Unknown(id), Owner::Item)
}

fn owners<'a>(windows: &'a [String], items: &'a [Item]) -> Vec<Owner<'a>> {
    let mut out: Vec<Owner> = vec![];
    for o in windows.iter().map(|w| owner(w, items)) {
        if !out.contains(&o) {
            out.push(o);
        }
    }
    out
}

/// 열려 있는 앱들의 아이콘 (한 변 side 픽셀). 디스크를 읽으므로 화면을 그리는 스레드에서 부르지 말 것
pub fn pictures(windows: &[String], side: u32) -> Vec<Picture> {
    if windows.is_empty() {
        return vec![];
    }
    let items = installed::read();
    let painter = Painter::new(&items);
    let draw = |o: Owner| match o {
        Owner::Pinned(i) => painter.icon(&APPS[i].icon, side),
        Owner::Item(item) => painter.item(item, side),
        Owner::Unknown(id) => painter.letter(id.rsplit('.').next().unwrap_or(id), side),
    };
    owners(windows, &items).into_iter().map(draw).collect()
}

#[test]
fn windows_become_apps() {
    let item = |id: &str, run: &[&str]| Item {
        id: id.into(),
        name: id.into(),
        words: vec![],
        icon: String::new(),
        run: run.iter().map(|r| r.to_string()).collect(),
        page: false,
        uses: 0,
    };
    let items = [item("org.gnome.Maps", &["maps"]), item("htop", &["foot", "-e", "htop"]), item("org.x.Editor", &["/usr/bin/editor"])];
    let windows = ["foot", "footclient", "org.gnome.maps", "editor", "org.x.Editor", "my.own.Thing", "foot"].map(String::from);
    let apps = owners(&windows, &items);
    assert_eq!(apps, [Owner::Pinned(1), Owner::Item(&items[0]), Owner::Item(&items[2]), Owner::Unknown("my.own.Thing")]);
}
