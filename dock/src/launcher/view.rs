//! 런처 그리기. 화면을 그리기 직전에 `prepare` 로 지금 모습(Scene)을 다 정해 두고, `draw` 는 그대로 그린다.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::{renderer, Renderer as _};
use iced::{alignment, font::Weight, Background, Border, Point, Rectangle, Size, Transformation};
use resvg::{tiny_skia, usvg};
use seon_theme::dock::MARGIN;
use seon_theme::launcher::*;
use seon_theme::{Palette, Rgba};
use seon_ui::{alpha, color, motion::enabled};

use super::{icons::Picture, ms, Center, Launcher};
use crate::art::straight;
use crate::bar::{Place, Renderer};

type Paragraph = <Renderer as text::Renderer>::Paragraph;

/// 끝이 흐려지는 길이 (굴릴 것이 더 있을 때)
const FADE_TOP: f32 = 22.0;
const FADE_BOTTOM: f32 = 30.0;
const SCROLLBAR: f32 = 3.0;
/// 입력 칸 안: 왼쪽 여백, 돋보기, 글자까지의 간격, 오른쪽 여백
const FIELD_PADDING: (f32, f32) = (13.0, 14.0);
const GLASS: f32 = 19.0;
const GAP: f32 = 10.0;
const RETURN: f32 = 16.0;
const CARET: Size = Size::new(2.0, 19.0);
/// 깜박임: 켜져 있는 시간. 한동안 안 치면 켜진 채로 쉰다 (가만히 있으면 다시 그리지 않게)
const BLINK: u64 = 530;
const BLINKS: u64 = 18;

const GLASS_SVG: &str = r#"<g stroke-width="2.3"><circle cx="10.8" cy="10.8" r="6.3"/><path d="M15.6 15.6L20 20"/></g>"#;
const RETURN_SVG: &str = r#"<path d="M19 6v5a3 3 0 0 1-3 3H5.5M9.5 10l-4 4 4 4" stroke-width="2.2"/>"#;

/// 이름을 (앞, 맞은 글자, 뒤)로 나눈 것과 그 폭들
type Label = Vec<(Paragraph, f32, bool)>;

/// 그림, 색, 크기
type Glyph = (&'static str, [u8; 3], u32);

#[derive(Default)]
pub struct View {
    scene: Scene,
    labels: HashMap<(usize, usize, usize, bool), Label>,
    /// 끝이 흐려진 아이콘
    faded: HashMap<(usize, [i32; 4]), (Handle, u8)>,
    /// 입력 칸의 작은 그림. 색 모드가 바뀌는 동안에는 색마다 새로 그린다
    glyphs: RefCell<HashMap<Glyph, Handle>>,
}

impl View {
    pub fn clear(&mut self) {
        self.labels.clear();
        self.faded.clear();
    }
}

#[derive(Default)]
struct Scene {
    /// 아이콘이 보이는 곳
    grid: Rectangle,
    light: Option<(Rectangle, f32)>,
    cells: Vec<Drawn>,
    scrollbar: Option<Rectangle>,
    center: Option<(Paragraph, Point, bool, f32)>,
    field: Option<Field>,
}

struct Drawn {
    image: Image,
    bounds: Rectangle,
    label: Vec<(Paragraph, Point, bool)>,
    label_opacity: f32,
    size: f32,
    center: Point,
}

struct Field {
    bounds: Rectangle,
    opacity: f32,
    glass: Rectangle,
    /// 글자가 보이는 곳
    text: Rectangle,
    typed: (Paragraph, Point),
    composing: (Paragraph, Point),
    underline: Option<Rectangle>,
    caret: Option<Rectangle>,
    placeholder: Option<(Paragraph, Point)>,
    hint: Option<(Paragraph, Point, Rectangle)>,
}

fn paragraph(content: &str, size: f32, weight: Weight) -> Paragraph {
    Paragraph::with_text(text::Text {
        content,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: text::LineHeight::default(),
        font: seon_theme::font::weight(weight),
        align_x: text::Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
}

/// 끝의 빈칸까지 센 폭
fn width(content: &str, size: f32, weight: Weight) -> f32 {
    let w = |s: &str| paragraph(s, size, weight).min_bounds().width;
    if content.ends_with(' ') { w(&format!("{content}.")) - w(".") } else { w(content) }
}

/// 이름이 길면 끝을 …로
fn fit(name: &str, weight: Weight) -> String {
    if width(name, 12.0, weight) <= LABEL_WIDTH {
        return name.into();
    }
    let mut short: Vec<char> = name.chars().collect();
    while short.pop().is_some() {
        let s = format!("{}…", short.iter().collect::<String>().trim_end());
        if width(&s, 12.0, weight) <= LABEL_WIDTH {
            return s;
        }
    }
    "…".into()
}

fn label(name: &str, from: usize, to: usize, bold: bool) -> Label {
    let weight = if bold { Weight::Semibold } else { Weight::Medium };
    let name: Vec<char> = fit(name, weight).chars().collect();
    let cut = |i: usize| i.min(name.len());
    [(0, from, false), (from, to, true), (to, usize::MAX, false)]
        .into_iter()
        .map(|(a, b, matched)| (name[cut(a)..cut(b)].iter().collect::<String>(), matched))
        .filter(|(s, _)| !s.is_empty())
        .map(|(s, matched)| (paragraph(&s, 12.0, weight), width(&s, 12.0, weight), matched))
        .collect()
}

/// 위아래 끝에서 얼마나 옅은가. y = 보이는 곳의 위 끝에서
fn edge(y: f32, height: f32, (top, bottom): (f32, f32)) -> f32 {
    let from = |d: f32, len: f32| if len > 0.0 { (d / len).clamp(0.0, 1.0) } else { 1.0 };
    from(y, top) * from(height - y, bottom)
}

impl Launcher {
    /// 지금의 판 (독의 판에서 열린 판 사이), 모서리
    pub fn plate(&self, place: &Place, dock: Rectangle, radius: f32, now: Instant) -> (Rectangle, f32) {
        let t = self.grown(now);
        let l = |a: f32, b: f32| a + (b - a) * t;
        let height = self.height.get(now);
        let bottom = place.bottom - MARGIN;
        let (left, right) = (place.snap(l(dock.x, place.center() - WIDTH / 2.0)), place.snap(l(dock.x + dock.width, place.center() + WIDTH / 2.0)));
        let top = place.snap(l(dock.y, bottom - height));
        (Rectangle { x: left, y: top, width: right - left, height: bottom - top }, l(radius, RADIUS))
    }

    /// 격자 기준 좌표로 (hover 에 넘길 값)
    pub fn locate(&self, place: &Place, p: Point) -> (f32, f32) {
        (p.x - (place.center() - WIDTH / 2.0 + PADDING), place.bottom - MARGIN - GRID_BOTTOM - p.y)
    }

    fn field_bounds(place: &Place) -> Rectangle {
        let y = place.snap(place.bottom - MARGIN - FIELD_BOTTOM - FIELD);
        Rectangle { x: place.snap(place.center() - WIDTH / 2.0 + PADDING), y, width: WIDTH - 2.0 * PADDING, height: FIELD }
    }

    pub fn over_field(&self, place: &Place, p: Point) -> bool {
        self.open && Self::field_bounds(place).contains(p)
    }

    /// 입력기에 알릴 글자 자리
    pub fn caret(&self, place: &Place) -> Rectangle {
        let f = Self::field_bounds(place);
        let caret = self.view.scene.field.as_ref().map_or(f.x + FIELD_PADDING.0 + GLASS + GAP, |f| f.composing.1.x);
        Rectangle { x: caret, y: f.center_y() - CARET.height / 2.0, width: 1.0, height: CARET.height }
    }

    /// 다음에 깜박일 때
    pub fn next_blink(&self, now: Instant) -> Option<Instant> {
        let n = now.saturating_duration_since(self.typed_at).as_millis() as u64 / BLINK;
        (self.open && enabled() && n < BLINKS).then(|| self.typed_at + ms((n + 1) * BLINK))
    }

    /// 지금 모습을 정한다
    pub fn prepare(&mut self, place: &Place, now: Instant) {
        if !self.shown(now) {
            self.view.scene = Scene::default();
            return;
        }
        let mut view = std::mem::take(&mut self.view);
        let left = place.center() - WIDTH / 2.0 + PADDING;
        let grid_bottom = place.bottom - MARGIN - GRID_BOTTOM;
        let height = self.height.get(now) - GRID_BOTTOM - PADDING;
        let grid = Rectangle { x: left, y: grid_bottom - height, width: WIDTH - 2.0 * PADDING, height };
        let (scroll, end) = (self.scroll.get(now), self.scroll_end());
        let fades = (scroll.clamp(0.0, FADE_TOP), (end - scroll).clamp(0.0, FADE_BOTTOM));
        // 칸의 왼쪽 위
        let at = |x: f32, y: f32| Point::new(place.snap(left + x), place.snap(grid_bottom - CELL + y - scroll));

        let mut cells = vec![];
        let (light_x, light_y, light_opacity) = (self.light.0.get(now), self.light.1.get(now), self.light.2.get(now));
        let picked = self.picked.filter(|_| self.open).map(|k| self.found[k].item);
        for (i, cell) in self.cells.iter().enumerate() {
            let opacity = cell.opacity.get(now);
            let p = at(cell.x.get(now), cell.y.get(now) + cell.drop.get(now));
            if opacity <= 0.0 || p.y >= grid_bottom || p.y + CELL <= grid.y {
                continue;
            }
            let picture = &self.catalog.pictures[i];
            let icon = Point::new(place.snap(p.x + (CELL - ICON) / 2.0), place.snap(p.y + ICON_TOP));
            let size = cell.size.get(now);
            let handle = view.icon(i, picture, icon.y - grid.y, height, fades, place.scale);
            // 화면 배율이 막 바뀌었으면 새로 그려질 때까지 늘여서
            let exact = size == 1.0 && self.catalog.scale == place.scale;
            let side = if exact { picture.side as f32 / place.scale } else { ICON };
            let bounds = Rectangle::new(Point::new(icon.x + 0.01 / place.scale, icon.y + 0.01 / place.scale), Size::new(side, side));
            let image = Image::new(handle).opacity(opacity).filter_method(if exact { FilterMethod::Nearest } else { FilterMethod::Linear }).snap(exact);

            let key = (i, cell.from, cell.to, picked == Some(i));
            let parts = view.labels.entry(key).or_insert_with(|| label(&self.catalog.items[i].name, key.1, key.2, key.3));
            let y = place.snap(p.y + ICON_TOP + ICON + LABEL_GAP);
            let mut x = place.snap(p.x + (CELL - parts.iter().map(|p| p.1).sum::<f32>()) / 2.0);
            let label = parts.iter().map(|(text, width, matched)| {
                let line = text.min_bounds().height;
                let point = Point::new(x, y + (LABEL_LINE - line) / 2.0);
                x += width;
                (text.clone(), point, *matched)
            });
            cells.push(Drawn {
                image,
                bounds,
                label: label.collect(),
                label_opacity: opacity * edge(y + LABEL_LINE / 2.0 - grid.y, height, fades),
                size,
                center: Point::new(p.x + CELL / 2.0, p.y + (ICON_TOP + ICON + LABEL_GAP + LABEL_LINE) / 2.0),
            });
        }
        view.faded.retain(|_, (_, unused)| {
            *unused += 1;
            *unused < 4
        });

        let light = (light_opacity > 0.0).then(|| (Rectangle::new(at(light_x, light_y), Size::new(CELL, CELL)), light_opacity));
        let scrollbar = (end > 0.0 && self.open).then(|| {
            let long = (height * height / (height + end)).max(28.0);
            let y = grid.y + 8.0 + scroll / end * (height - 16.0 - long);
            Rectangle { x: place.center() + WIDTH / 2.0 - 4.0 - SCROLLBAR, y, width: SCROLLBAR, height: long }
        });
        let center = self.center.as_ref().map(|c| (c, self.center_opacity.get(now))).filter(|c| c.1 > 0.0).map(|(c, opacity)| {
            let (text, strong) = match c {
                Center::Sum(s) => (paragraph(s, 34.0, Weight::Semibold), true),
                Center::Nothing(s) => (paragraph(s, 13.0, Weight::Normal), false),
            };
            let size = text.min_bounds();
            let point = Point::new(place.center() - size.width / 2.0, grid_bottom - CELL / 2.0 - size.height / 2.0);
            (text, point, strong, opacity)
        });
        let field = self.prepare_field(place, now);
        view.scene = Scene { grid, light, cells, scrollbar, center, field };
        self.view = view;
    }

    fn prepare_field(&self, place: &Place, now: Instant) -> Option<Field> {
        let opacity = self.field.get(now);
        if opacity <= 0.0 {
            return None;
        }
        let bounds = Self::field_bounds(place);
        let middle = bounds.center_y();
        let centered = |x: f32, text: &Paragraph| Point::new(x, middle - text.min_bounds().height / 2.0);
        let square = |x: f32, side: f32| Rectangle { x: place.snap(x), y: place.snap(middle - side / 2.0), width: side, height: side };
        let glass = square(bounds.x + FIELD_PADDING.0, GLASS);

        let hint = match (self.sum, self.picked) {
            (Some(_), _) => Some("복사".to_string()),
            (None, Some(k)) => {
                let item = &self.catalog.items[self.found[k].item];
                Some(format!("{}{} 열기", if item.page { "설정 · " } else { "" }, item.name))
            }
            _ => None,
        };
        let mut right = bounds.x + bounds.width - FIELD_PADDING.1;
        let hint = hint.map(|h| {
            let icon = square(right - RETURN, RETURN);
            let text = paragraph(&h, 12.0, Weight::Normal);
            let point = centered(icon.x - 6.0 - text.min_bounds().width, &text);
            right = point.x - GAP;
            (text, point, icon)
        });

        let left = glass.x + GLASS + GAP;
        let area = Rectangle { x: left, y: bounds.y, width: (right - left).max(0.0), height: FIELD };
        const TEXT: (f32, Weight) = (15.0, Weight::Medium);
        let (typed_width, composing_width) = (width(&self.typed, TEXT.0, TEXT.1), width(&self.composing, TEXT.0, TEXT.1));
        // 길면 치는 곳이 보이게 왼쪽으로 민다
        let start = left - (typed_width + composing_width + 1.0 + CARET.width - area.width).max(0.0);
        let text = |s: &str, x: f32| {
            let p = paragraph(s, TEXT.0, TEXT.1);
            // 빈 글도 줄 높이는 같게
            let line = paragraph("가", TEXT.0, TEXT.1).min_bounds().height;
            (p, Point::new(x, middle - line / 2.0))
        };
        let composing_x = start + typed_width;
        let underline = (!self.composing.is_empty()).then(|| Rectangle { x: composing_x, y: place.snap(middle + 9.5), width: composing_width, height: 2.0 });
        let blink = now.saturating_duration_since(self.typed_at).as_millis() as u64 / BLINK;
        let caret = (self.open && (!enabled() || blink >= BLINKS || blink.is_multiple_of(2))).then(|| Rectangle {
            x: place.snap(composing_x + composing_width + 1.0),
            y: place.snap(middle - CARET.height / 2.0),
            width: CARET.width,
            height: CARET.height,
        });
        let placeholder = (self.typed.is_empty() && self.composing.is_empty()).then(|| {
            let p = paragraph("앱, 설정, 계산", TEXT.0, Weight::Normal);
            let point = centered(left + 1.0 + CARET.width + 3.0, &p);
            (p, point)
        });
        Some(Field { bounds, opacity, glass, text: area, typed: text(&self.typed, start), composing: text(&self.composing, composing_x), underline, caret, placeholder, hint })
    }

    /// 판 위에 그린다. 판 밖으로는 나가지 않는다
    pub fn draw(&self, r: &mut Renderer, p: &Palette, plate: Rectangle) {
        let scene = &self.view.scene;
        let quad = |bounds: Rectangle, radius: f32| renderer::Quad { bounds, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() };
        let paint = |c: Rgba, k: f32| Background::Color(alpha(color(c), k));

        if let Some(grid) = scene.grid.intersection(&plate).filter(|_| !scene.cells.is_empty() || scene.light.is_some()) {
            r.with_layer(grid, |r| {
                if let Some((bounds, k)) = scene.light {
                    r.fill_quad(quad(bounds, INNER_RADIUS), paint(p.picked, k));
                }
                for cell in &scene.cells {
                    let draw = |r: &mut Renderer| {
                        r.draw_image(cell.image.clone(), cell.bounds, grid);
                        for (text, at, matched) in &cell.label {
                            let c = if *matched { p.primary } else { p.on_surface };
                            r.fill_paragraph(text, *at, alpha(color(c), cell.label_opacity), grid);
                        }
                    };
                    if cell.size == 1.0 {
                        draw(r);
                    } else {
                        let c = cell.center;
                        let t = Transformation::translate(c.x, c.y) * Transformation::scale(cell.size) * Transformation::translate(-c.x, -c.y);
                        r.with_transformation(t, draw);
                    }
                }
            });
        }
        r.with_layer(plate, |r| {
            if let Some(bar) = scene.scrollbar {
                r.fill_quad(quad(bar, SCROLLBAR / 2.0), paint(p.outline, 0.55));
            }
            if let Some((text, at, strong, k)) = &scene.center {
                r.fill_paragraph(text, *at, alpha(color(if *strong { p.on_surface } else { p.hint }), *k), plate);
            }
            if let Some(f) = &scene.field {
                self.draw_field(r, p, f, plate);
            }
        });
    }

    fn draw_field(&self, r: &mut Renderer, p: &Palette, f: &Field, plate: Rectangle) {
        let k = f.opacity;
        let quad = |bounds: Rectangle, radius: f32| renderer::Quad { bounds, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() };
        r.fill_quad(quad(f.bounds, INNER_RADIUS), Background::Color(alpha(color(p.hover), k)));
        let icon = |r: &mut Renderer, svg, bounds: Rectangle| {
            let mut glyphs = self.view.glyphs.borrow_mut();
            if glyphs.len() > 4 {
                glyphs.clear();
            }
            let key = (svg, rgb(p.hint), (bounds.width * self.catalog.scale).round() as u32);
            let handle = glyphs.entry(key).or_insert_with(|| glyph(key.0, key.1, key.2)).clone();
            r.draw_image(Image::new(handle).opacity(k).filter_method(FilterMethod::Nearest).snap(true), bounds, plate);
        };
        icon(r, GLASS_SVG, f.glass);
        if let Some((text, at, enter)) = &f.hint {
            r.fill_paragraph(text, *at, alpha(color(p.hint), k), plate);
            icon(r, RETURN_SVG, *enter);
        }
        let Some(area) = f.text.intersection(&plate) else { return };
        let ink = alpha(color(p.on_surface), k);
        r.with_layer(area, |r| {
            if let Some((text, at)) = &f.placeholder {
                r.fill_paragraph(text, *at, alpha(color(p.hint), k), area);
            }
            r.fill_paragraph(&f.typed.0, f.typed.1, ink, area);
            r.fill_paragraph(&f.composing.0, f.composing.1, ink, area);
            for bar in [f.underline, f.caret].into_iter().flatten() {
                r.fill_quad(quad(bar, 1.0), Background::Color(alpha(color(p.primary), k)));
            }
        });
    }
}

fn rgb(c: Rgba) -> [u8; 3] {
    [c.0, c.1, c.2]
}

/// 24칸 선 그림 → 픽셀
fn glyph(body: &str, [r, g, b]: [u8; 3], side: u32) -> Handle {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="none" stroke="rgb({r},{g},{b})" stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>"#
    );
    let side = side.max(1);
    let mut map = tiny_skia::Pixmap::new(side, side).unwrap();
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("launcher glyph");
    let k = side as f32 / 24.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    Handle::from_rgba(side, side, straight(&map))
}

impl View {
    /// 아이콘 그림. 굴리는 끝에 걸려 있으면 그만큼 옅어지게. y = 보이는 곳의 위 끝에서 아이콘까지
    fn icon(&mut self, item: usize, picture: &Picture, y: f32, height: f32, fades: (f32, f32), scale: f32) -> Handle {
        let clear = |fade: f32, gap: f32| fade <= 0.0 || gap >= fade;
        if clear(fades.0, y) && clear(fades.1, height - y - ICON) {
            return picture.handle.clone();
        }
        let q = |v: f32| (v * scale * 4.0).round() as i32;
        let key = (item, [q(y), q(height), q(fades.0), q(fades.1)]);
        let (handle, unused) = self.faded.entry(key).or_insert_with(|| {
            let mut rgba = picture.rgba.to_vec();
            for (row, line) in rgba.chunks_exact_mut(picture.side as usize * 4).enumerate() {
                let k = edge(y + (row as f32 + 0.5) * ICON / picture.side as f32, height, fades);
                line.iter_mut().skip(3).step_by(4).for_each(|a| *a = (*a as f32 * k).round() as u8);
            }
            (Handle::from_rgba(picture.side, picture.side, rgba), 0)
        });
        *unused = 0;
        handle.clone()
    }
}
