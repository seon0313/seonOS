//! 런처: 독이 위로 자라며 열린다. 앱과 설정 화면을 찾고, 계산을 한다.
//!
//!   (이 파일)    - 상태: 무엇을 찾았고, 어디에 놓이고, 무엇을 골랐나
//!   view.rs      - 그리기
//!   motion.rs    - 움직이는 값
//!   search.rs    - 찾기 (두벌식, 첫소리, 한영 실수)   calc.rs - 계산
//!   설치된 앱과 아이콘은 apps/ (seon-apps)
//!
//! 열고 닫는 것은 컴포지터가 정한다 (seon-ipc `Launcher`): 단축키, 바깥 클릭, 키보드 포커스가 한곳에서 맞게.
//! 자리는 모두 판의 아래 끝을 기준으로 한다. 판은 위로만 자라므로 독의 아이콘은 움직이지 않는다.

mod calc;
mod motion;
mod search;
mod view;

use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::keyboard::{key::Named, Key, Modifiers};
use seon_apps::{installed, Item, Painter, Picture};
use seon_theme::launcher::{CELL, COLUMNS, GRID_BOTTOM, ICON, MAX_ROWS, PADDING};

use motion::{ms, Track};
use search::Hit;
use view::View;

/// 설치된 앱과 그려 둔 아이콘
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub items: Vec<Item>,
    pictures: Vec<Picture>,
    scale: f32,
}

impl Catalog {
    pub fn load(scale: f32) -> Self {
        let items = installed::read();
        let painter = Painter::new(&items);
        let side = (ICON * scale).round() as u32;
        let pictures = items.iter().map(|item| painter.item(item, side)).collect();
        Self { pictures, items, scale }
    }
}

/// 키나 마우스로 하기로 한 일
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Close,
    /// 몇 번째 것을 연다
    Run(usize),
    Copy(String),
}

/// 앱 하나의 칸. 자리는 (격자 왼쪽 끝, 맨 아랫줄 칸의 위 끝) 기준
#[derive(Clone, Debug)]
struct Cell {
    /// 지금 찾은 것 가운데 있나 (아니면 사라지는 중이거나 없다)
    on: bool,
    x: Track,
    y: Track,
    opacity: Track,
    size: Track,
    /// 열릴 때 아래에서 올라오는 거리
    drop: Track,
    /// 이름에서 맞은 글자
    from: usize,
    to: usize,
}

impl Default for Cell {
    fn default() -> Self {
        let at = Track::at;
        Self { on: false, x: at(0.0), y: at(0.0), opacity: at(0.0), size: at(1.0), drop: at(0.0), from: 0, to: 0 }
    }
}

/// 아이콘 대신 가운데에 보이는 것
#[derive(Clone, Debug, PartialEq)]
enum Center {
    Sum(String),
    Nothing(String),
}

/// 칸들을 새로 놓는 까닭 (움직임이 다르다)
#[derive(Clone, Copy, PartialEq)]
enum Why {
    Open,
    Filter,
    Pick,
}

pub struct Launcher {
    catalog: Arc<Catalog>,
    pub open: bool,
    /// 하기로 한 일이 있어 곧 닫힌다 (Enter 를 누르고 있어도 한 번만)
    leaving: bool,
    /// 0 = 독, 1 = 다 열림
    grow: Track,
    /// 열린 판의 높이
    height: Track,
    /// 입력 칸의 투명도
    field: Track,
    opened: Instant,
    /// 판이 자랄 수 있는 높이
    room: f32,

    typed: String,
    composing: String,
    /// 지금 보이는 것이 이 말로 찾은 것
    query: String,
    typed_at: Instant,

    found: Vec<Hit>,
    sum: Option<f64>,
    picked: Option<usize>,
    cells: Vec<Cell>,
    /// 고른 자리의 바탕
    light: (Track, Track, Track),
    /// 한 화면에 보이는 줄 수, 굴린 거리와 끝
    view_rows: f32,
    rows: usize,
    scroll: Track,
    center: Option<Center>,
    center_opacity: Track,

    pressed: Option<usize>,
    pointer: Option<(f32, f32)>,
    view: View,
}

impl Launcher {
    pub fn new() -> Self {
        let (at, now) = (Track::at, Instant::now());
        Self {
            catalog: Default::default(),
            open: false,
            leaving: false,
            grow: at(0.0),
            height: at(0.0),
            field: at(0.0),
            opened: now,
            room: 0.0,
            typed: String::new(),
            composing: String::new(),
            query: String::new(),
            typed_at: now,
            found: vec![],
            sum: None,
            picked: None,
            cells: vec![],
            light: (at(0.0), at(0.0), at(0.0)),
            view_rows: 1.0,
            rows: 1,
            scroll: at(0.0),
            center: None,
            center_opacity: at(0.0),
            pressed: None,
            pointer: None,
            view: View::default(),
        }
    }

    /// 독이 얼마나 자랐나 (0 이면 그냥 독)
    pub fn grown(&self, now: Instant) -> f32 {
        self.grow.get(now)
    }

    /// 조금이라도 보이나
    pub fn shown(&self, now: Instant) -> bool {
        self.open || self.grown(now) > 0.0
    }

    /// 앱 목록이 바뀌었으면 받는다. 같은 앱의 칸은 있던 자리에서 이어진다
    pub fn set_catalog(&mut self, catalog: &Arc<Catalog>, now: Instant) {
        if Arc::ptr_eq(&self.catalog, catalog) {
            return;
        }
        let old = std::mem::replace(&mut self.catalog, catalog.clone());
        let mut cells = vec![Cell::default(); catalog.items.len()];
        for (item, cell) in old.items.iter().zip(&self.cells) {
            if let Some(i) = catalog.items.iter().position(|new| new.id == item.id) {
                cells[i] = cell.clone();
            }
        }
        self.cells = cells;
        self.view.clear();
        if self.open {
            self.find(Why::Filter, now);
        }
    }

    pub fn set_open(&mut self, open: bool, room: f32, now: Instant) {
        self.room = room;
        if self.open == open {
            return;
        }
        self.open = open;
        self.leaving = false;
        self.pressed = None;
        if open {
            self.opened = now;
            self.typed_at = now;
            self.typed.clear();
            self.composing.clear();
            self.grow.go(1.0, motion::GROW, ms(0), now);
            self.field.go(1.0, motion::ENTER, ms(40).mul_f32(1.0 - self.field.get(now)), now);
            self.find(Why::Open, now);
        } else {
            self.grow.go(0.0, motion::MOVE, ms(0), now);
            self.field.go(0.0, motion::LEAVE, ms(0), now);
            self.light.2.go(0.0, motion::LEAVE, ms(0), now);
            self.center_opacity.go(0.0, motion::LEAVE, ms(0), now);
            for cell in &mut self.cells {
                cell.on = false;
                cell.opacity.go(0.0, motion::LEAVE, ms(0), now);
            }
        }
    }

    // ── 입력

    /// 글자판에서 바로 온 글자 (영문, 숫자)
    pub fn insert(&mut self, text: &str) {
        self.typed.extend(text.chars().filter(|c| !c.is_control()));
        self.typed_at = Instant::now();
    }

    pub fn compose(&mut self, text: &str) {
        self.composing = text.into();
        self.typed_at = Instant::now();
    }

    /// 친 것이 바뀌었으면 다시 찾는다. 조합이 끝나며 같은 말이 또 와도 고른 것은 그대로 둔다
    pub fn refresh(&mut self, now: Instant) {
        if self.open && self.query != format!("{}{}", self.typed, self.composing) {
            self.find(Why::Filter, now);
        }
    }

    pub fn key(&mut self, key: &Key, mods: Modifiers, text: Option<&str>, now: Instant) -> Option<Act> {
        if self.leaving {
            return None;
        }
        let act = self.decide(key, mods, text, now);
        self.leaving = act.is_some();
        act
    }

    fn decide(&mut self, key: &Key, mods: Modifiers, text: Option<&str>, now: Instant) -> Option<Act> {
        self.refresh(now);
        let (n, at) = (self.found.len(), self.picked);
        // 아무것도 안 골랐으면 어느 화살표든 첫 앱부터
        let go = |to: fn(usize, usize) -> usize| (n > 0).then(|| at.map_or(0, |c| to(c, n)));
        const C: usize = COLUMNS;
        let to = match key {
            Key::Named(Named::Escape) => return Some(Act::Close),
            Key::Named(Named::Enter) => return self.enter(),
            Key::Named(Named::ArrowDown) => go(|c, n| if c + C < n { c + C } else if c / C < (n - 1) / C { n - 1 } else { c }),
            Key::Named(Named::ArrowUp) => go(|c, _| c.checked_sub(C).unwrap_or(c)),
            Key::Named(Named::Tab) if mods.shift() => go(|c, n| (c + n - 1) % n),
            Key::Named(Named::ArrowLeft) => go(|c, n| (c + n - 1) % n),
            Key::Named(Named::ArrowRight | Named::Tab) => go(|c, n| (c + 1) % n),
            Key::Named(Named::Backspace) => {
                if mods.control() {
                    self.typed.clear();
                } else {
                    self.typed.pop();
                }
                self.typed_at = now;
                None
            }
            _ if mods.control() || mods.alt() || mods.logo() => None,
            _ => {
                if let Some(text) = text {
                    self.insert(text);
                }
                None
            }
        };
        if let Some(k) = to {
            self.pick(k, true, now);
        }
        None
    }

    fn enter(&mut self) -> Option<Act> {
        match (self.sum, self.picked) {
            (Some(v), _) => Some(Act::Copy(calc::plain(v))),
            (None, Some(k)) => {
                let item = self.found[k].item;
                self.press(Some(item), Instant::now());
                Some(Act::Run(item))
            }
            _ => None,
        }
    }

    fn pick(&mut self, k: usize, reveal: bool, now: Instant) {
        self.picked = Some(k);
        let end = self.scroll_end();
        if reveal && end > 0.0 {
            // 고른 줄이 다 보이게. 끝이 흐려지므로 조금 더 넉넉히
            let row = (k / COLUMNS) as f32 * CELL;
            let top = self.scroll.to().min((row - 20.0).max(0.0)).max(row + CELL + 20.0 - self.view_rows * CELL).clamp(0.0, end);
            self.scroll.go(top, motion::PICK, ms(0), now);
        }
        self.arrange(Why::Pick, now);
    }

    fn press(&mut self, item: Option<usize>, now: Instant) {
        for (i, cell) in self.cells.iter_mut().enumerate() {
            if Some(i) == item {
                cell.size.go(0.92, motion::PICK, ms(0), now);
            } else if self.pressed == Some(i) && cell.on {
                cell.size.go(1.0, motion::PICK, ms(0), now);
            }
        }
        self.pressed = item;
    }

    /// 마우스가 판 안 (x = 격자 왼쪽 끝부터, y = 격자 아래 끝에서 위로)에 있다
    pub fn hover(&mut self, at: Option<(f32, f32)>, now: Instant) {
        let moved = at.is_some() && self.pointer != at;
        self.pointer = at;
        // 열리는 동안 지나가는 칸은 고르지 않는다
        if !moved || !self.open || now < self.opened + motion::GROW.duration {
            return;
        }
        if let Some(k) = self.cell_at(now).filter(|k| self.picked != Some(*k)) {
            self.pick(k, false, now);
        }
    }

    pub fn button(&mut self, down: bool, now: Instant) -> Option<Act> {
        let item = self.cell_at(now).filter(|_| self.open).map(|k| self.found[k].item);
        if down {
            self.press(item, now);
            return None;
        }
        let pressed = self.pressed;
        if pressed.is_some() && pressed == item && !self.leaving {
            self.leaving = true;
            return item.map(Act::Run);
        }
        self.press(None, now);
        None
    }

    fn cell_at(&self, now: Instant) -> Option<usize> {
        let (x, up) = self.pointer?;
        if up < 0.0 || up >= self.view_rows * CELL {
            return None;
        }
        (0..self.found.len()).find(|&k| {
            let (cx, cy) = self.spot(k);
            let y = CELL - up + self.scroll.get(now);
            (cx..cx + CELL).contains(&x) && (cy..cy + CELL).contains(&y)
        })
    }

    pub fn wheel(&mut self, by: f32, smooth: bool, now: Instant) {
        let to = (self.scroll.to() + by).clamp(0.0, self.scroll_end());
        if smooth {
            self.scroll.go(to, motion::PICK, ms(0), now);
        } else {
            self.scroll.jump(to);
        }
    }

    // ── 찾기와 자리

    fn scroll_end(&self) -> f32 {
        (self.rows as f32 - self.view_rows).max(0.0) * CELL
    }

    fn find(&mut self, why: Why, now: Instant) {
        self.query = format!("{}{}", self.typed, self.composing);
        let text = self.query.trim();
        let items = &self.catalog.items;
        self.found = if text.is_empty() {
            (0..items.len()).filter(|&i| !items[i].page).map(|item| Hit { item, from: 0, to: 0 }).collect()
        } else {
            search::search(items, text)
        };
        // 숫자만 쳤으면 이름에 그 숫자가 든 앱이 먼저
        let number = text.chars().all(|c| c.is_ascii_digit() || c == '.');
        self.sum = if number && !self.found.is_empty() { None } else { calc::calc(text) };
        if self.sum.is_some() {
            self.found.clear();
        }
        self.picked = (!text.is_empty() && !self.found.is_empty()).then_some(0);
        let center = match self.sum {
            Some(v) => Some(Center::Sum(format!("= {}", calc::pretty(v)))),
            None if self.found.is_empty() && !text.is_empty() => Some(Center::Nothing(format!("‘{text}’에 대한 결과가 없습니다."))),
            None => None,
        };
        match center {
            Some(c) => {
                self.center = Some(c);
                self.center_opacity.go(1.0, motion::ENTER, ms(60).mul_f32(1.0 - self.center_opacity.get(now)), now);
            }
            None => self.center_opacity.go(0.0, motion::LEAVE, ms(0), now),
        }

        self.rows = self.found.len().div_ceil(COLUMNS).max(1);
        // 화면이 낮으면 덜 자란다 (상단바와 12 떨어지게)
        let most = ((self.room - seon_theme::dock::MARGIN - 12.0 - GRID_BOTTOM - PADDING) / CELL).clamp(1.0, MAX_ROWS);
        self.view_rows = (self.rows as f32).min(most);
        let height = GRID_BOTTOM + self.view_rows * CELL + PADDING;
        if self.grow.get(now) == 0.0 {
            self.height.jump(height);
            self.scroll.jump(0.0);
        } else {
            self.height.go(height, motion::MOVE, ms(0), now);
            self.scroll.go(0.0, motion::MOVE, ms(0), now);
        }
        self.arrange(why, now);
    }

    /// k 번째 결과의 자리 (굴리기 전)
    fn spot(&self, k: usize) -> (f32, f32) {
        let n = self.found.len();
        let left = if n <= COLUMNS { (COLUMNS - n) as f32 * CELL / 2.0 } else { 0.0 };
        (left + (k % COLUMNS) as f32 * CELL, (k / COLUMNS) as f32 * CELL - (self.view_rows - 1.0) * CELL)
    }

    fn arrange(&mut self, why: Why, now: Instant) {
        // 아직 보이는 것은 그 자리에서 이어서, 안 보이는 것은 새 자리에서 바로
        let slide = |t: &mut Track, to: f32, seen: bool, preset| if seen { t.go(to, preset, ms(0), now) } else { t.jump(to) };
        if why != Why::Pick {
            let mut place = vec![None; self.cells.len()];
            for (k, hit) in self.found.iter().enumerate() {
                place[hit.item] = Some((self.spot(k), *hit));
            }
            for (cell, place) in self.cells.iter_mut().zip(place) {
                let Some(((x, y), hit)) = place else {
                    if std::mem::take(&mut cell.on) {
                        cell.opacity.go(0.0, motion::LEAVE, ms(0), now);
                        cell.size.go(0.84, motion::LEAVE, ms(0), now);
                    }
                    continue;
                };
                let was = cell.opacity.get(now);
                let seen = was > 0.01;
                slide(&mut cell.x, x, seen, motion::MOVE);
                slide(&mut cell.y, y, seen, motion::MOVE);
                (cell.from, cell.to) = (hit.from, hit.to);
                if std::mem::replace(&mut cell.on, true) {
                    continue;
                }
                // 이미 조금 보이면 덜 기다린다
                let wait = |d: Duration| d.mul_f32(1.0 - was);
                if why == Why::Open {
                    if !seen {
                        cell.size.jump(1.0);
                        cell.drop.jump(14.0);
                    }
                    let up = (-y / CELL).round().clamp(0.0, 4.0) as u64;
                    let delay = wait(ms(80 + up * 30));
                    cell.opacity.go(1.0, motion::APPEAR, delay, now);
                    cell.drop.go(0.0, motion::RISE, delay, now);
                    cell.size.go(1.0, motion::RISE, delay, now);
                } else {
                    if !seen {
                        cell.size.jump(0.84);
                        cell.drop.jump(0.0);
                    }
                    cell.opacity.go(1.0, motion::ENTER, wait(ms(60)), now);
                    cell.drop.go(0.0, motion::ENTER, ms(0), now);
                    cell.size.go(1.0, motion::ENTER, wait(ms(60)), now);
                }
            }
        }
        let spot = self.picked.map(|k| self.spot(k));
        let (x, y, opacity) = &mut self.light;
        let was = opacity.get(now);
        match spot {
            Some((px, py)) => {
                let preset = if why == Why::Pick { motion::PICK } else { motion::MOVE };
                slide(x, px, was > 0.01, preset);
                slide(y, py, was > 0.01, preset);
                let delay = if why == Why::Pick { ms(0) } else { ms(140).mul_f32(1.0 - was) };
                opacity.go(1.0, motion::ENTER, delay, now);
            }
            None => opacity.go(0.0, motion::LEAVE, ms(0), now),
        }
    }

    /// 아직 움직이나
    pub fn busy(&self, now: Instant) -> bool {
        let tracks = [&self.grow, &self.height, &self.field, &self.scroll, &self.center_opacity, &self.light.0, &self.light.1, &self.light.2];
        self.shown(now)
            && (tracks.iter().any(|t| t.busy(now)) || self.cells.iter().any(|c| [&c.x, &c.y, &c.opacity, &c.size, &c.drop].iter().any(|t| t.busy(now))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher(names: &[&str]) -> (Launcher, Instant) {
        let items = names.iter().map(|n| Item {
            id: n.to_string(),
            name: n.to_string(),
            words: vec![],
            icon: String::new(),
            run: vec![],
            page: n.starts_with("화면"),
            uses: 0,
        });
        let mut l = Launcher::new();
        let now = Instant::now();
        l.set_catalog(&Arc::new(Catalog { items: items.collect(), ..Default::default() }), now);
        l.set_open(true, 868.0, now);
        (l, now)
    }

    fn press(l: &mut Launcher, key: Named, now: Instant) -> Option<Act> {
        l.key(&Key::Named(key), Modifiers::empty(), None, now)
    }

    const APPS: [&str; 9] = ["게임", "계산기", "날씨", "사진", "설정", "시계", "음악", "파일", "화면 배율"];

    #[test]
    fn opens_with_every_app_and_nothing_picked() {
        let (mut l, now) = launcher(&APPS);
        assert_eq!((l.found.len(), l.picked, l.view_rows), (8, None, 2.0));
        assert_eq!(l.height.to(), 316.0);
        assert_eq!(press(&mut l, Named::Enter, now), None);
        // 첫 화살표는 첫 앱
        press(&mut l, Named::ArrowDown, now);
        assert_eq!(l.picked, Some(0));
        press(&mut l, Named::ArrowDown, now);
        assert_eq!(l.picked, Some(6));
        press(&mut l, Named::ArrowRight, now);
        press(&mut l, Named::Tab, now);
        assert_eq!(l.picked, Some(0));
        assert_eq!(press(&mut l, Named::Enter, now), Some(Act::Run(0)));
        // 닫히기 전에 또 눌러도 한 번만
        assert_eq!(press(&mut l, Named::Enter, now), None);
        l.leaving = false;
        assert_eq!(press(&mut l, Named::Escape, now), Some(Act::Close));
    }

    #[test]
    fn same_words_again_keep_the_pick() {
        let (mut l, now) = launcher(&APPS);
        l.compose("ㅅ");
        l.refresh(now);
        assert_eq!((l.found.len(), l.picked), (3, Some(0)));
        press(&mut l, Named::ArrowRight, now);
        // 화살표가 조합을 끝내며 같은 말이 정해진 글자로 온다
        l.compose("");
        l.insert("ㅅ");
        l.refresh(now);
        assert_eq!(l.picked, Some(1));
        l.insert("ㅈ");
        l.refresh(now);
        assert_eq!((l.found.len(), l.picked), (2, Some(0)));
    }

    #[test]
    fn sums_and_nothing() {
        let (mut l, now) = launcher(&APPS);
        l.insert("12*30");
        assert_eq!(press(&mut l, Named::Enter, now), Some(Act::Copy("360".into())));
        assert_eq!(l.center, Some(Center::Sum("= 360".into())));
        l.leaving = false;
        l.typed.clear();
        l.insert("리모컨");
        assert_eq!(press(&mut l, Named::Enter, now), None);
        assert!(matches!(l.center, Some(Center::Nothing(_))));
        assert_eq!(l.height.to(), 224.0);
    }

    #[test]
    fn filtering_midway_never_jumps() {
        let (mut l, now) = launcher(&APPS);
        let mut t = now;
        let snap = |l: &Launcher, t: Instant| {
            let cells = l.cells.iter().map(|c| (c.opacity.get(t), c.x.get(t), c.y.get(t))).collect::<Vec<_>>();
            (l.height.get(t), l.grown(t), cells)
        };
        for (step, text) in ["", "ㅅ", "시", "", "ㅅ", "ㅅㅈ", ""].iter().enumerate() {
            t += ms(70);
            let before = snap(&l, t);
            l.typed = text.to_string();
            l.refresh(t);
            if step == 4 {
                l.set_open(false, 868.0, t);
                l.set_open(true, 868.0, t);
            }
            let after = snap(&l, t);
            assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
            for (b, a) in before.2.iter().zip(&after.2) {
                assert!((b.0 - a.0).abs() < 0.01);
                // 보이던 칸은 제자리
                assert!(b.0 <= 0.01 || ((b.1 - a.1).abs() < 0.01 && (b.2 - a.2).abs() < 0.01));
            }
        }
    }

    #[test]
    fn many_apps_scroll() {
        let names: Vec<String> = (0..40).map(|i| format!("앱{i:02}")).collect();
        let (mut l, now) = launcher(&names.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!((l.rows, l.view_rows), (7, MAX_ROWS));
        press(&mut l, Named::ArrowLeft, now);
        press(&mut l, Named::ArrowLeft, now);
        assert_eq!(l.picked, Some(39));
        assert_eq!(l.scroll.to(), l.scroll_end());
        press(&mut l, Named::ArrowRight, now);
        assert_eq!((l.picked, l.scroll.to()), (Some(0), 0.0));
        l.wheel(1e6, true, now);
        assert_eq!(l.scroll.to(), l.scroll_end());
        // 낮은 화면
        l.set_open(false, 0.0, now);
        l.set_open(true, 368.0, now);
        assert!(l.height.to() <= 368.0 - 18.0);
    }
}
