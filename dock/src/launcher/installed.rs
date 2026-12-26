//! 설치된 앱: `.desktop` 파일 읽기와 실행, 많이 쓴 순서.
//!
//! 폴더 찾는 순서와 규칙은 freedesktop 데스크톱 항목 규격을 따른다. 같은 이름의 파일은 앞 폴더의 것만 쓴다.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use seon_config::program;

use crate::apps::{APPS, SETTINGS};

/// 런처에 나오는 것 하나
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// 데스크톱 파일 이름 (org.gnome.Maps), 설정 화면이면 `settings:display`
    pub id: String,
    pub name: String,
    /// 영어 이름과 열쇠말, 소문자
    pub words: Vec<String>,
    /// 아이콘 이름이나 파일 경로
    pub icon: String,
    pub run: Vec<String>,
    /// 설정 화면: 찾을 때만 나온다
    pub page: bool,
    pub uses: u32,
}

impl super::search::Named for Item {
    fn name(&self) -> &str {
        &self.name
    }
    fn words(&self) -> &[String] {
        &self.words
    }
    fn uses(&self) -> u32 {
        self.uses
    }
}

/// `$XDG_DATA_HOME`, `$XDG_DATA_DIRS` 와 Flatpak
pub fn data_dirs() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let own = set("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from);
    let system = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs = vec![own.clone()];
    dirs.extend(std::env::split_paths(&system));
    dirs.extend([own.join("flatpak/exports/share"), "/var/lib/flatpak/exports/share".into()]);
    let mut seen = HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// 가나다순. 설정 화면은 맨 뒤
pub fn read() -> Vec<Item> {
    let uses = uses();
    let mut items = vec![];
    let mut seen = HashSet::new();
    for dir in data_dirs() {
        let root = dir.join("applications");
        for path in files(&root) {
            // 폴더 안에 있으면 kde/okular.desktop → kde-okular
            let Ok(inner) = path.strip_prefix(&root) else { continue };
            let id = inner.with_extension("").to_string_lossy().replace('/', "-");
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(item) = std::fs::read_to_string(&path).ok().and_then(|text| parse(&id, &text)) else { continue };
            items.push(item);
        }
    }
    let settings = &APPS[SETTINGS];
    items.push(own(settings.ids[0], settings.name, "settings preferences control panel", settings.run[0], false));
    items.sort_by_cached_key(|a| order(&a.name));
    for (id, name, words) in PAGES {
        items.push(own(&format!("settings:{id}"), name, words, &format!("{} {id}", settings.run[0]), true));
    }
    for item in &mut items {
        item.uses = uses.get(&item.id).copied().unwrap_or(0);
    }
    items
}

/// 설정 앱의 섹션 (settings/src/sections/mod.rs 의 `id`)
const PAGES: [(&str, &str, &str); 4] = [
    ("appearance", "모양", "appearance theme wallpaper dark light 배경 테마 어두운 밝은"),
    ("windows", "창", "windows buttons 버튼"),
    ("display", "디스플레이", "display screen scale 화면 배율"),
    ("about", "이 컴퓨터 정보", "about computer info 정보"),
];

fn own(id: &str, name: &str, words: &str, run: &str, page: bool) -> Item {
    let list = |s: &str| s.split(' ').map(Into::into).collect();
    Item { id: id.into(), name: name.into(), words: list(words), icon: String::new(), run: list(run), page, uses: 0 }
}

/// 한글이 먼저, 그다음 영문 (대소문자는 같게)
fn order(name: &str) -> (bool, String) {
    let hangul = name.chars().next().is_some_and(|c| !c.is_ascii());
    (!hangul, name.to_lowercase())
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "desktop") {
            out.push(path);
        } else if entry.file_type().is_ok_and(|t| t.is_dir()) {
            out.extend(files(&path));
        }
    }
    out
}

/// 보여 줄 앱이면 Item
fn parse(id: &str, text: &str) -> Option<Item> {
    let mut keys: HashMap<&str, &str> = HashMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if let Some((k, v)) = line.split_once('=').filter(|_| inside && !line.starts_with('#')) {
            keys.entry(k.trim_end()).or_insert(v.trim_start());
        }
    }
    let get = |k: &str| keys.get(k).copied().filter(|v| !v.is_empty());
    let on = |k: &str| get(k) == Some("true");
    // 다른 데스크톱 전용이면 뺀다 (GNOME 설정 등)
    let elsewhere = get("OnlyShowIn").is_some_and(|v| !v.split(';').any(|d| d == DESKTOP)) || get("NotShowIn").is_some_and(|v| v.split(';').any(|d| d == DESKTOP));
    if get("Type") != Some("Application") || on("NoDisplay") || on("Hidden") || elsewhere {
        return None;
    }
    if get("TryExec").is_some_and(|t| if t.contains('/') { !Path::new(t).exists() } else { program::find(t).is_none() }) {
        return None;
    }
    let local = |k: &str| get(&format!("{k}[ko]")).or_else(|| get(k)).map(unescape);
    let name = local("Name")?;
    let mut run = split(&unescape(get("Exec")?));
    run.retain_mut(|a| {
        // %f %U 처럼 열 파일을 넣을 자리는 비운다
        if a.len() == 2 && a.starts_with('%') && a != "%%" {
            return false;
        }
        *a = a.replace("%%", "%");
        true
    });
    if on("Terminal") {
        let terminal = &APPS.iter().find(|a| a.name == "터미널")?.run;
        let terminal = terminal.iter().find(|t| program::find(t).is_some())?;
        run.splice(0..0, [terminal.to_string(), if *terminal == "gnome-terminal" { "--".into() } else { "-e".into() }]);
    }
    let program = run.first()?.rsplit('/').next()?.to_lowercase();
    let mut words: Vec<String> = vec![];
    let mut add = |w: &str| {
        let w = w.trim().to_lowercase();
        if !w.is_empty() && !words.contains(&w) {
            words.push(w);
        }
    };
    let english = unescape(get("Name")?);
    add(&english);
    english.split(|c: char| !c.is_alphanumeric()).for_each(&mut add);
    [get("GenericName"), get("GenericName[ko]")].into_iter().flatten().for_each(&mut add);
    [get("Keywords"), get("Keywords[ko]")].into_iter().flatten().flat_map(|k| k.split(';')).for_each(&mut add);
    add(&program);
    Some(Item { id: id.into(), name, words, icon: get("Icon").unwrap_or_default().into(), run, page: false, uses: 0 })
}

/// `.desktop` 의 OnlyShowIn / NotShowIn 에 쓰는 이름
const DESKTOP: &str = "seonOS";

fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('s') => out.push(' '),
                Some('n' | 't' | 'r') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some(c) => out.extend(['\\', c]),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

/// Exec 을 낱말로 (큰따옴표 안의 빈칸은 그대로)
fn split(exec: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut any) = (vec![], String::new(), false, false);
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => word.extend(chars.next()),
            c if c.is_whitespace() && !quoted => {
                if any || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        out.push(word);
    }
    out
}

impl Item {
    pub fn launch(&mut self) {
        let Some((bin, args)) = self.run.split_first() else { return };
        // seon-settings 는 독과 같은 폴더에 있을 수 있다
        let path = if bin.contains('/') { bin.into() } else { program::find(bin).unwrap_or_else(|| bin.into()) };
        let mut command = Command::new(path);
        command.args(args);
        if let Some(home) = std::env::var_os("HOME") {
            command.current_dir(home);
        }
        program::spawn(command);
        self.uses += 1;
        used(&self.id);
    }
}

/// `$XDG_STATE_HOME/seonos/launcher`: 한 줄에 `횟수 <TAB> 앱`
fn uses_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("seonos/launcher")
}

fn uses() -> HashMap<String, u32> {
    let text = std::fs::read_to_string(uses_path()).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, id)| Some((id.into(), n.parse().ok()?))).collect()
}

fn used(id: &str) {
    let mut all = uses();
    *all.entry(id.into()).or_default() += 1;
    let mut lines: Vec<_> = all.iter().map(|(id, n)| format!("{n}\t{id}\n")).collect();
    lines.sort();
    let path = uses_path();
    let saved = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, lines.concat()));
    if let Err(e) = saved {
        eprintln!("쓴 횟수 저장 실패: {e}");
    }
}

/// 앱이 설치되거나 지워지면 `changed` 를 부른다 (따로 도는 스레드에서 부르고, 가만히 있을 땐 깨어나지 않는다)
pub fn watch(changed: impl FnMut() -> bool) -> std::io::Result<()> {
    use inotify::{Inotify, WatchMask};
    let mut changed = changed;
    let mut inotify = Inotify::init()?;
    for dir in data_dirs() {
        // 없는 폴더는 건너뛴다
        let _ = inotify.watches().add(dir.join("applications"), WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::DELETE | WatchMask::MOVED_FROM);
    }
    let mut buf = [0; 4096];
    loop {
        let _ = inotify.read_events_blocking(&mut buf)?;
        // 여러 파일이 한꺼번에 바뀌므로 잠잠해질 때까지 기다린다
        std::thread::sleep(std::time::Duration::from_millis(800));
        while inotify.read_events(&mut buf).is_ok_and(|mut e| e.next().is_some()) {}
        if !changed() {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAPS: &str = "# 주석\n[Desktop Entry]\nType=Application\nName=Maps\nName[ko]=지도\nKeywords=Travel;Directions;\nKeywords[ko]=여행;\nExec=gapplication launch \"org.gnome Maps\" %U --x=%%\nIcon=org.gnome.Maps\n[Desktop Action new]\nName=New\nExec=no\n";

    #[test]
    fn desktop_entries() {
        let item = parse("org.gnome.Maps", MAPS).unwrap();
        assert_eq!(item.name, "지도");
        assert_eq!(item.run, ["gapplication", "launch", "org.gnome Maps", "--x=%"]);
        assert_eq!(item.words, ["maps", "travel", "directions", "여행", "gapplication"]);
        for hide in ["NoDisplay=true", "Hidden=true", "OnlyShowIn=GNOME;Unity;", "TryExec=/no/such", "NotShowIn=KDE;seonOS;"] {
            assert_eq!(parse("a", &MAPS.replace("Icon=", &format!("{hide}\nIcon="))), None, "{hide}");
        }
        assert!(parse("a", &MAPS.replace("Icon=", "NotShowIn=KDE;\nIcon=")).is_some());
    }

    #[test]
    fn hangul_comes_first() {
        let mut names = ["foot", "사진", "Zed", "가계부", "Files"];
        names.sort_by_cached_key(|n| order(n));
        assert_eq!(names, ["가계부", "사진", "Files", "foot", "Zed"]);
    }
}
