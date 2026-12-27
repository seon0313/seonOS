//! 아이콘. 어떤 앱이든 독과 같은 판 모양이 되게 한다.
//!
//!   1. 독에 있는 앱과 흔한 앱(own.rs) - seonOS 그림
//!   2. 설정 화면 - 회색 판에 그 화면의 선 그림
//!   3. 나머지 - 앱의 아이콘을 회색 판 위에 40/64 크기로
//!   4. 아이콘이 없거나 읽을 수 없으면 - 회색 판에 이름의 첫 글자

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::advanced::image::Handle;
use resvg::{tiny_skia, usvg};

use crate::installed::{data_dirs, Item};
use crate::own::OWN;
use crate::pinned::{Icon, APPS, DARK_EDGE};
use crate::tile;

/// 앱 아이콘과 첫 글자를 올리는 판, 설정 화면의 판
const PLAIN: &str = "#e6e7ec";
const PAGE: &str = "#dcdee4";

/// 그려 둔 아이콘 (투명도를 곱하지 않은 RGBA)
#[derive(Clone, Debug)]
pub struct Picture {
    pub side: u32,
    pub rgba: Arc<[u8]>,
    pub handle: Handle,
}

/// 아이콘 그리기. 설치된 앱 전체를 보고 어느 앱이 seonOS 그림을 쓸지 먼저 정해 둔다
pub struct Painter<'a> {
    own: HashMap<&'a str, &'static Icon>,
    themes: Themes,
    options: usvg::Options<'static>,
}

impl<'a> Painter<'a> {
    pub fn new(items: &'a [Item]) -> Self {
        let mut taken = HashSet::new();
        let own = owners(items).into_iter().filter(|(id, _)| taken.insert(*id)).collect();
        let mut options = usvg::Options::default();
        options.fontdb_mut().load_font_data(seon_theme::font::FILES[2].to_vec());
        Self { own, themes: Themes::scan(), options }
    }

    /// 한 변이 side 픽셀인 아이콘
    pub fn item(&self, item: &Item, side: u32) -> Picture {
        if let Some(icon) = self.own.get(item.id.as_str()) {
            return self.icon(icon, side);
        }
        let page = item.id.strip_prefix("settings:").and_then(page).and_then(|s| paint(&s, &self.options, side, 1));
        page.or_else(|| paint(&on_tile(&self.themes.find(&item.icon)?)?, &self.options, side, 4)).unwrap_or_else(|| self.letter(&item.name, side))
    }

    pub fn icon(&self, icon: &Icon, side: u32) -> Picture {
        paint(&tile::svg(icon.base, icon.edge, icon.art, false), &self.options, side, 1).unwrap_or_else(|| blank(side))
    }

    /// 아이콘이 없는 앱: 이름의 첫 글자
    pub fn letter(&self, name: &str, side: u32) -> Picture {
        paint(&letter(name), &self.options, side, 1).unwrap_or_else(|| blank(side))
    }
}

fn blank(side: u32) -> Picture {
    picture_of(tiny_skia::Pixmap::new(side.max(1), side.max(1)).unwrap())
}

/// seonOS 그림을 입힐 앱들. 종류마다 하나씩
fn owners(items: &[Item]) -> Vec<(&str, &'static Icon)> {
    let docked = APPS.iter().map(|a| (a.ids, a.run, &a.icon));
    let kinds = docked.chain(OWN.iter().map(|o| (o.ids, &[][..], &o.icon)));
    let listed = |ids: &[&str], i: &Item| ids.iter().any(|id| i.id.eq_ignore_ascii_case(id));
    kinds
        .filter_map(|(ids, run, icon)| {
            // 독은 run 의 앞에 있는 것부터 띄우므로, 같은 앱에 같은 그림이 가게 그 순서로 먼저 본다
            let by_run = run.iter().filter_map(|r| r.split(' ').next()).find_map(|r| {
                let mut same = items.iter().filter(|i| !i.page && i.run.first().is_some_and(|b| b.rsplit('/').next() == Some(r)));
                // 터미널에서 도는 다른 프로그램(foot -e htop)은 터미널이 아니다
                same.clone().find(|i| listed(ids, i)).or_else(|| same.find(|i| i.run.len() == 1))
            });
            let item = by_run.or_else(|| ids.iter().find_map(|id| items.iter().find(|i| i.id.eq_ignore_ascii_case(id))))?;
            Some((item.id.as_str(), icon))
        })
        .collect()
}

/// 설정 화면의 선 그림 (settings/src/sections/mod.rs 와 같은 그림)
fn page(id: &str) -> Option<String> {
    let line = match id {
        "appearance" => r##"<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 0 0 16z" fill="#3a3d46"/>"##,
        "windows" => r#"<rect x="3.5" y="5" width="17" height="14" rx="3"/><path d="M3.5 9h17"/>"#,
        "display" => r#"<rect x="3" y="4.5" width="18" height="12" rx="2.5"/><path d="M9 20h6M12 16.5V20"/>"#,
        "about" => r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 11.3v4.7M12 8h.01"/>"#,
        _ => return None,
    };
    let line = format!(
        r##"<g transform="translate(13.4 13.4) scale(1.55)" fill="none" stroke="#3a3d46" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">{line}</g>"##
    );
    Some(tile::svg(PAGE, DARK_EDGE, &line, false))
}

fn on_tile(file: &Path) -> Option<String> {
    let path = file.to_str()?.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    Some(tile::svg(PLAIN, DARK_EDGE, &format!(r#"<image x="12" y="12" width="40" height="40" href="{path}"/>"#), false))
}

fn letter(name: &str) -> String {
    let c = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().next().unwrap();
    let family = seon_theme::font::FAMILY;
    let text = format!(r##"<text x="32" y="42.5" text-anchor="middle" font-family="{family}" font-size="30" font-weight="600" fill="#4d4f5a">{c}</text>"##);
    tile::svg(PLAIN, DARK_EDGE, &text, false)
}

/// `fine` 배로 크게 그린 뒤 줄인다 (큰 PNG 를 바로 줄이면 거칠어진다). 그림을 못 읽으면 None
fn paint(svg: &str, options: &usvg::Options, side: u32, fine: u32) -> Option<Picture> {
    let tree = usvg::Tree::from_str(svg, options).ok()?;
    if svg.contains("<image") && !has_image(tree.root()) {
        return None;
    }
    let big = (side * fine).max(1);
    let k = big as f32 / 64.0;
    let mut map = tiny_skia::Pixmap::new(big, big)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    if fine > 1 {
        let mut small = tiny_skia::Pixmap::new(side.max(1), side.max(1))?;
        let data = map.data();
        for (i, out) in small.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i as u32 % side * fine, i as u32 / side * fine);
            for (c, out) in out.iter_mut().enumerate() {
                let sum: u32 = (0..fine * fine).map(|n| data[(((y + n / fine) * big + x + n % fine) * 4) as usize + c] as u32).sum();
                *out = ((sum + fine * fine / 2) / (fine * fine)) as u8;
            }
        }
        map = small;
    }
    Some(picture_of(map))
}

fn has_image(group: &usvg::Group) -> bool {
    group.children().iter().any(|n| match n {
        usvg::Node::Group(g) => has_image(g),
        // SVG 아이콘은 안쪽 그림으로 풀려 있다
        usvg::Node::Image(_) => true,
        _ => false,
    })
}

fn picture_of(map: tiny_skia::Pixmap) -> Picture {
    let (side, rgba) = (map.width(), tile::straight(&map));
    Picture { side, handle: Handle::from_rgba(side, side, rgba.clone()), rgba: rgba.into() }
}

/// 아이콘 테마 폴더들. 앱이 가져온 것(hicolor)부터 보고, 없으면 설치된 다른 테마에서
struct Themes {
    /// (apps 폴더, 크기). 앞에 있을수록 먼저
    dirs: Vec<PathBuf>,
}

impl Themes {
    fn scan() -> Self {
        let mut found: Vec<(u32, u32, PathBuf)> = vec![];
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".icons");
        let bases = data_dirs().into_iter().map(|d| d.join("icons")).chain([home]);
        for theme in bases.flat_map(|b| dirs(&b)) {
            let rank = match theme.file_name().and_then(|n| n.to_str()) {
                Some("hicolor") => 0,
                Some("Adwaita") => 1,
                _ => 2,
            };
            // 크기/apps (hicolor) 또는 apps/크기 (breeze)
            for a in dirs(&theme) {
                for b in dirs(&a) {
                    let (a, b_name) = (name_of(&a), name_of(&b));
                    let size = if b_name == "apps" { a } else if a == "apps" { b_name } else { continue };
                    found.push((rank, preference(&size), b));
                }
            }
        }
        found.sort();
        Self { dirs: found.into_iter().map(|f| f.2).chain(data_dirs().into_iter().map(|d| d.join("pixmaps"))).collect() }
    }

    fn find(&self, icon: &str) -> Option<PathBuf> {
        if icon.is_empty() {
            return None;
        }
        if icon.starts_with('/') {
            return Some(PathBuf::from(icon)).filter(|p| p.is_file());
        }
        // 확장자까지 적는 앱도 있다
        let name = icon.strip_suffix(".png").or_else(|| icon.strip_suffix(".svg")).unwrap_or(icon);
        self.dirs.iter().find_map(|d| ["svg", "png"].iter().map(|e| d.join(format!("{name}.{e}"))).find(|p| p.is_file()))
    }
}

fn dirs(path: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// 크기 폴더 이름의 순서 (작을수록 먼저): SVG, 그다음 128 에 가까운 큰 것, 그다음 작은 것
fn preference(size: &str) -> u32 {
    if size.starts_with("scalable") {
        return 0;
    }
    match size.split(['x', '@']).next().and_then(|n| n.parse::<u32>().ok()) {
        Some(n) if n >= 128 => n,
        Some(n) => 100_000 - n,
        None => 200_000, // symbolic 등
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_sharp_sizes() {
        let mut sizes = ["16x16", "512x512", "scalable", "symbolic", "128x128", "48x48", "256x256@2"];
        sizes.sort_by_key(|s| preference(s));
        assert_eq!(sizes, ["scalable", "128x128", "256x256@2", "512x512", "48x48", "16x16", "symbolic"]);
    }

    #[test]
    fn every_own_icon_draws() {
        let options = usvg::Options::default();
        for o in OWN {
            assert!(paint(&tile::svg(o.icon.base, o.icon.edge, o.icon.art, false), &options, 52, 1).is_some(), "{}", o.ids[0]);
        }
        for p in ["appearance", "windows", "display", "about"] {
            assert!(paint(&page(p).unwrap(), &options, 52, 1).is_some());
        }
    }
}
