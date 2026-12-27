//! 설치 앱의 부품: 단추, 카드, 입력 칸, 디스크 막대, 단계 표시, 그림들.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::widget::{column, container, row, text_input, Space};
use iced::{border, window, Alignment, Background, Border, Color, Element, Event, Length, Padding, Rectangle, Size, Theme};
use image::imageops::{self, FilterType};
use seon_anim::{preset, Animation};
use seon_config::{ButtonSide, Wallpaper};
use seon_icons::Glyph;
use seon_theme::{radius, window as titlebar, Palette, Rgba};
use seon_ui::motion::{self, Tween};
use seon_ui::{color, glyph, icon, mix, surface, swap, Look, Phase};

use crate::engine::{Kind, Part, GB};
use crate::look::{body, say, tint, touched, Shade, Tint, W};
use crate::Message;

pub type El<'a> = Element<'a, Message>;

/// 창 안의 정해진 자리에 (시트의 좌표 그대로)
pub fn at<'a>(x: f32, y: f32, width: f32, content: impl Into<El<'a>>) -> El<'a> {
    container(container(content).width(width)).padding(Padding { top: y, left: x, ..Padding::ZERO }).into()
}

/// 겹쳐 놓은 것들로 한 화면
pub fn page<'a>(parts: impl IntoIterator<Item = El<'a>>) -> El<'a> {
    iced::widget::Stack::with_children(parts).width(Length::Fill).height(Length::Fill).into()
}

// ── 단추

const BUTTON: f32 = 36.0;

/// 채운 단추. `label` 이나 `strong` 이 바뀌면 부드럽게 넘어간다
pub fn button<'a>(label: &'static str, strong: bool, on: Option<Message>) -> El<'a> {
    fill(label, strong, on, |p, on| {
        let base = mix(color(p.secondary_container), color(p.primary), on);
        (base, mix(color(p.on_secondary_container), color(p.on_primary), on))
    })
    .into()
}

/// 지우는 단추
pub fn erase<'a>(label: &'static str, on: Message) -> El<'a> {
    fill(label, true, Some(on), |_, _| (color(tint().erase), color(tint().on_erase))).width(Length::Fill).center_x().into()
}

pub fn wide<'a>(label: &'static str, on: Message) -> El<'a> {
    fill(label, false, Some(on), |p, _| (color(p.secondary_container), color(p.on_secondary_container))).width(Length::Fill).center_x().into()
}

fn fill<'a>(label: &'static str, strong: bool, on: Option<Message>, colors: impl Fn(&Palette, f32) -> (Color, Color) + 'a) -> seon_ui::Surface<'a, Message> {
    // 짧은 이름은 폭이 모두 같다 (92)
    let short = label.chars().count() <= 4;
    let label = swap(label, |l| say(*l, 13.0, W::Semibold).into()).center();
    let b = surface(label, move |p, s| {
        let (base, ink) = colors(p, s.on);
        let k = 0.4 + 0.6 * s.enabled;
        Look::new(seon_ui::alpha(touched(base, s.hover, s.press), k), seon_ui::alpha(ink, k)).radius(radius::FULL)
    });
    let b = b.selected(strong).on_press_maybe(on).height(BUTTON).center_x();
    if short { b.width(92) } else { b.padding([0, 20]) }
}

/// 글자만 있는 단추
pub fn plain<'a>(label: &'static str, on: Message) -> El<'a> {
    surface(say(label, 13.0, W::Semibold), |p, s| Look::new(seon_ui::over(Color::TRANSPARENT, p.hover, s.hover.max(s.press)), color(p.on_surface_variant)).radius(radius::FULL))
        .on_press(on)
        .padding([0, 12])
        .height(BUTTON)
        .into()
}

/// 강조 색의 글자 단추 ("변경")
pub fn link<'a>(label: &'static str, on: Message) -> El<'a> {
    surface(say(label, 13.0, W::Semibold), |p, s| Look::new(Color::TRANSPARENT, touched(color(p.primary), s.hover, s.press))).on_press(on).padding([0, 4]).height(38).into()
}

// ── 묶음

pub fn head<'a>(title: &'static str, hint: &'static str) -> El<'a> {
    let text = column![say(title, 24.0, W::Bold).line_height(1.3), body(hint).hint()].spacing(6).align_x(Alignment::Center);
    at(0.0, 44.0, 860.0, container(text).center_x(Length::Fill))
}

pub fn card<'a>(content: impl Into<El<'a>>, padding: impl Into<Padding>) -> El<'a> {
    container(content).padding(padding).width(Length::Fill).style(|_| container::Style { background: Some(color(tint().card).into()), border: border::rounded(16), ..Default::default() }).into()
}

/// 길어지면 스크롤. 막대는 넘칠 때만 가늘게
pub fn scroll<'a>(content: impl Into<El<'a>>) -> El<'a> {
    use iced::widget::scrollable::{self, Direction, Scrollbar};
    let bar = Direction::Vertical(Scrollbar::new().width(4).scroller_width(4).margin(3));
    iced::widget::scrollable(content)
        .direction(bar)
        .height(Length::Shrink)
        .style(|t, status| {
            let mut style = scrollable::default(t, status);
            style.vertical_rail.background = None;
            style.vertical_rail.scroller.background = seon_ui::alpha(color(seon_ui::palette(t).on_surface_variant), 0.5).into();
            style.vertical_rail.scroller.border = border::rounded(2);
            style
        })
        .into()
}

/// 카드 안의 줄 사이 선
pub fn line<'a>() -> El<'a> {
    container(Space::new()).width(Length::Fill).height(1).style(|t| container::Style { background: Some(color(seon_ui::palette(t).hairline).into()), ..Default::default() }).into()
}

/// 이름 | 값 | (단추)
pub fn fact<'a>(name: impl Into<String>, value: impl Into<String>, height: f32, more: Option<El<'a>>) -> El<'a> {
    let name = container(say(name.into(), 13.0, W::Semibold)).width(104);
    row![name, container(body(value.into()).hint()).width(Length::Fill)].push(more).align_y(Alignment::Center).height(height).into()
}

/// 여럿 중 하나
pub fn choice<'a>(options: impl IntoIterator<Item = (String, bool, Message)>, padding: f32) -> El<'a> {
    seon_ui::segmented_on(options, padding, || color(tint().well))
}

// ── 입력 칸

/// 칸의 바탕. 키보드를 받고 있으면 테두리가 생긴다
pub fn well<'a>(id: &'static str, hint: &str, value: &str, height: f32, wrong: bool) -> text_input::TextInput<'a, Message> {
    let y = (height - 13.0 * 1.3) / 2.0;
    text_input(hint, value).id(id).size(13).line_height(1.3).padding([y, 12.0]).width(Length::Fill).style(move |t, status| {
        let (p, c) = (seon_ui::palette(t), tint());
        let focused = matches!(status, text_input::Status::Focused { .. });
        let ring = if focused { color(seon_theme::color::FOCUS.faded(motion::opacity())) } else { color(c.bad) };
        text_input::Style {
            background: color(c.well).into(),
            border: Border { radius: radius::SM.into(), width: if focused { 2.0 } else { wrong as u8 as f32 }, color: ring },
            icon: color(p.hint),
            placeholder: color(p.on_surface.faded(0.5)),
            value: color(p.on_surface),
            selection: color(p.primary.faded(0.35)),
        }
    })
}

// ── 직접 그리기

type Drawing<'a> = Box<dyn Fn(&mut iced::Renderer, Rectangle, &Palette, &Tint) + 'a>;

/// 상태도 움직임도 없는 그림
struct Paint<'a> {
    size: Size<Length>,
    draw: Drawing<'a>,
}

pub fn paint<'a>(width: impl Into<Length>, height: f32, draw: impl Fn(&mut iced::Renderer, Rectangle, &Palette, &Tint) + 'a) -> El<'a> {
    Element::new(Paint { size: Size::new(width.into(), Length::Fixed(height)), draw: Box::new(draw) })
}

impl<M> Widget<M, Theme, iced::Renderer> for Paint<'_> {
    fn size(&self) -> Size<Length> {
        self.size
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.size.width, self.size.height)
    }

    fn draw(&self, _: &Tree, r: &mut iced::Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        (self.draw)(r, layout.bounds(), &seon_ui::palette(theme), &tint());
    }
}

/// 둥근 네모 하나
pub fn block(r: &mut iced::Renderer, bounds: Rectangle, radius: f32, fill: Rgba, edge: Option<Rgba>) {
    let border = Border { radius: radius.into(), width: if edge.is_some() { 1.0 } else { 0.0 }, color: color(edge.unwrap_or(fill)) };
    r.fill_quad(renderer::Quad { bounds, border, ..Default::default() }, Background::Color(color(fill)));
}

pub fn inside(b: Rectangle, x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle { x: b.x + x, y: b.y + y, width, height }
}

// ── 창 단추 (컴포지터의 decorations 와 같은 모양)

/// 단추 하나의 폭과 높이 (Windows 식)
const BOX: Size = Size::new(46.0, 40.0);

pub fn mark(shape: Glyph, cx: f64, cy: f64, size: f64, w: f64, h: f64) -> String {
    let body = seon_icons::glyph(shape, cx, cy, size, seon_icons::ON);
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#)
}

/// 최소화, 최대화, 닫기 글리프를 이 상자 크기로 (미리보기에도 쓴다)
pub fn windows_mark<'a>(shape: Glyph, width: f32, height: f32) -> El<'a> {
    glyph(mark(shape, 23.0, 20.0, 9.0, BOX.width as f64, BOX.height as f64), width, height)
}

/// 닫기와 최소화는 독으로 들어간다. 최대화는 할 일이 없다
pub fn window_buttons<'a>(side: ButtonSide, hover: bool) -> El<'a> {
    if side == ButtonSide::Left {
        let light = |i: usize, c: Rgba, shape| {
            let mark = hover.then(|| icon(&mark(shape, 6.0, 6.0, 5.0, 12.0, 12.0).replace("255,255,255", "0,0,0"), 12.0, 12.0).opacity(0.6_f32));
            let dot = container(mark).width(12).height(12).style(move |_| container::Style { background: Some(color(c.faded(motion::opacity())).into()), border: border::rounded(6), ..Default::default() });
            let dot = container(dot).padding(Padding { left: 4.0, right: 4.0, top: 14.0, bottom: 14.0 });
            let press = (i < 2).then_some(Message::Tuck);
            surface(dot, |p, _| Look::new(Color::TRANSPARENT, color(p.on_surface))).on_press_maybe(press).into()
        };
        use seon_theme::color::{CLOSE, MAXIMIZE, MINIMIZE};
        let lights = row([(CLOSE, Glyph::Close), (MINIMIZE, Glyph::Minimize), (MAXIMIZE, Glyph::Maximize)].into_iter().enumerate().map(|(i, (c, g))| light(i, c, g)));
        let group = iced::widget::mouse_area(lights).on_enter(Message::Lights(true)).on_exit(Message::Lights(false));
        let x = (titlebar::LIGHT_INSET - titlebar::LIGHT_GAP / 2.0) as f32;
        return container(group).padding(Padding { left: x, ..Padding::ZERO }).into();
    }
    let button = |shape, close: bool, on: Message| {
        let look = move |p: &Palette, s: Phase| {
            let fill = if close { Rgba(0xe8, 0x11, 0x23, motion::opacity()) } else { p.hover };
            let hover = s.hover.max(s.press);
            let mut look = Look::new(seon_ui::over(Color::TRANSPARENT, fill, hover), if close { mix(color(p.on_surface), Color::WHITE, hover) } else { color(p.on_surface) });
            if close {
                look.border.radius = border::Radius::default().top_right(titlebar::RADIUS as f32);
            }
            look
        };
        surface(windows_mark(shape, BOX.width, BOX.height), look).on_press(on).into()
    };
    let buttons: [El; 3] = [button(Glyph::Minimize, false, Message::Tuck), button(Glyph::Square, false, Message::Nothing), button(Glyph::Close, true, Message::Tuck)];
    container(row(buttons)).align_right(Length::Fill).into()
}

// ── 디스크 막대

pub fn size(bytes: u64) -> String {
    let gb = bytes as f64 / GB as f64;
    match gb {
        g if g >= 1000.0 && g % 1000.0 == 0.0 => format!("{}TB", g / 1000.0),
        g if g < 10.0 => format!("{}GB", (g * 10.0).round() / 10.0),
        g => format!("{}GB", g.round()),
    }
}

fn paint_of(kind: Kind, c: &Tint) -> Option<Rgba> {
    match kind {
        Kind::System => Some(c.system),
        Kind::Windows => Some(c.windows),
        Kind::Data => Some(c.data),
        Kind::SeonOs => Some(c.seonos),
        Kind::Free => None,
    }
}

/// 빈 공간: 점선 테두리만
fn dashed(r: &mut iced::Renderer, b: Rectangle, radius: f32, ink: Rgba) {
    let (w, h) = (b.width, b.height);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}"><rect x="0.5" y="0.5" width="{}" height="{}" rx="{radius}" fill="none" stroke="rgb(255,255,255)" stroke-dasharray="3 2"/></svg>"#,
        w - 1.0,
        h - 1.0
    );
    icon::paint(&svg, r, color(ink), b, &Rectangle::INFINITE);
}

/// 칸 사이는 2, 아무리 작아도 폭 5
fn widths(parts: &[Part], room: f32) -> Vec<f32> {
    const GAP: f32 = 2.0;
    let sum: u64 = parts.iter().map(|p| p.bytes).sum::<u64>().max(1);
    let want: Vec<f32> = parts.iter().map(|p| (p.bytes as f64 / sum as f64) as f32 * room - GAP).map(|w| w.max(5.0)).collect();
    let extra = want.iter().sum::<f32>() + GAP * parts.len().saturating_sub(1) as f32 - room;
    let loose: f32 = want.iter().filter(|w| **w > 5.0).sum();
    want.iter().map(|w| if extra > 0.0 && *w > 5.0 { w - extra * w / loose } else { *w }).collect()
}

pub fn bar<'a>(parts: Vec<Part>, height: f32) -> El<'a> {
    paint(Length::Fill, height, move |r, b, p, c| {
        let mut x: f32 = 0.0;
        for (part, w) in parts.iter().zip(widths(&parts, b.width)) {
            let at = inside(b, x.round(), 0.0, (x + w).round() - x.round(), height);
            match paint_of(part.kind, c) {
                Some(fill) => block(r, at, 3.0, fill, None),
                None => dashed(r, at, 2.5, p.on_surface_variant),
            }
            x += w + 2.0;
        }
    })
}

/// 막대 아래의 이름과 크기
pub fn legend<'a>(parts: &[Part]) -> El<'a> {
    let items = parts.iter().map(|part| {
        let kind = part.kind;
        let dot = paint(8, 8.0, move |r, b, p, c| match paint_of(kind, c) {
            Some(fill) => block(r, b, 2.5, fill, None),
            None => block(r, b, 2.5, Rgba(0, 0, 0, 0.0), Some(p.on_surface_variant)),
        });
        let name = row![dot, say(part.name.clone(), 12.0, W::Medium), say(size(part.bytes), 12.0, W::Normal).quiet()];
        name.spacing(6).align_y(Alignment::Center).into()
    });
    row(items).spacing(16).wrap().into()
}

pub fn swatch<'a>(kind: Kind) -> El<'a> {
    paint(9, 9.0, move |r, b, _, c| block(r, b, 3.0, paint_of(kind, c).unwrap_or(c.system), None))
}

// ── 단계 표시

/// 지금 단계는 길게. 넘어가면 부드럽게 늘고 준다
pub fn ticks<'a>(count: usize, current: usize) -> El<'a> {
    Element::new(Ticks { count, current })
}

struct Ticks {
    count: usize,
    current: usize,
}

const TICK: (f32, f32, f32) = (10.0, 22.0, 6.0);

impl<M> Widget<M, Theme, iced::Renderer> for Ticks {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Vec<(Tween, Tween)>>()
    }

    fn state(&self) -> tree::State {
        // 길이, 지나온 정도
        let one = |i: usize| (Tween::new(i == self.current, motion::TOGGLE), Tween::new(i <= self.current, motion::TOGGLE));
        tree::State::new((0..self.count).map(one).collect::<Vec<_>>())
    }

    fn size(&self) -> Size<Length> {
        let n = self.count as f32;
        Size::new(Length::Fixed((n - 1.0) * (TICK.0 + TICK.2) + TICK.1), Length::Fixed(4.0))
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let s = Widget::<M, Theme, iced::Renderer>::size(self);
        layout::atomic(limits, s.width, s.height)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, _: Layout<'_>, _: mouse::Cursor, _: &iced::Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let now = Instant::now();
            for (i, (long, passed)) in tree.state.downcast_mut::<Vec<(Tween, Tween)>>().iter_mut().enumerate() {
                long.set(i == self.current, now);
                passed.set(i <= self.current, now);
                if long.busy(now) || passed.busy(now) {
                    shell.request_redraw();
                }
            }
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let (now, p, b) = (Instant::now(), seon_ui::palette(theme), layout.bounds());
        let mut x = 0.0;
        for (long, passed) in tree.state.downcast_ref::<Vec<(Tween, Tween)>>() {
            let on = long.get(now);
            let width = TICK.0 + (TICK.1 - TICK.0) * on;
            block(r, inside(b, x, 0.0, width, 4.0), 2.0, p.separator.mix(p.on_surface_variant, passed.get(now)).mix(p.primary, on), None);
            x += width + TICK.2;
        }
    }
}

// ── 배경 그림

type Key = (Wallpaper, bool, u32, u32, u32);

thread_local! {
    static PICTURES: RefCell<HashMap<Key, Handle>> = RefCell::new(HashMap::new());
}

/// 두 배 크기로 만들어 둔 그림: 폭에 맞춰 줄이고 가운데를 남긴다
fn picture(key: Key) -> Handle {
    let (wallpaper, dark, width, height, corner) = key;
    let make = || {
        let full = image::load_from_memory_with_format(wallpaper.small(dark), image::ImageFormat::Jpeg).map(|i| i.into_rgba8()).unwrap_or_default();
        let (w, h) = (width * 2, height * 2);
        let tall = (full.height() * w).div_ceil(full.width().max(1)).max(h);
        let all = imageops::resize(&full, w, tall, FilterType::CatmullRom);
        round(imageops::crop_imm(&all, 0, (tall - h) / 2, w, h).to_image(), corner as f32 * 2.0)
    };
    PICTURES.with(|c| c.borrow_mut().entry(key).or_insert_with(make).clone())
}

/// 모서리를 둥글게 비운다
fn round(mut image: image::RgbaImage, radius: f32) -> Handle {
    let (w, h) = (image.width() as f32, image.height() as f32);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let (dx, dy) = ((radius - x).max(x - (w - radius)).max(0.0), (radius - y).max(y - (h - radius)).max(0.0));
        pixel[3] = ((radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
    }
    Handle::from_rgba(image.width(), image.height(), image.into_raw())
}

/// 고르는 그림: 왼쪽 반은 밝을 때, 오른쪽 반은 어두울 때
pub fn halves<'a>(wallpaper: Wallpaper, width: u32, height: u32, corner: u32) -> El<'a> {
    thread_local! {
        static HALVES: RefCell<HashMap<Wallpaper, Handle>> = RefCell::new(HashMap::new());
    }
    let make = || {
        let (w, h) = (width * 2, height * 2);
        let full = image::load_from_memory_with_format(wallpaper.thumb(), image::ImageFormat::Jpeg).map(|i| i.into_rgba8()).unwrap_or_default();
        round(imageops::resize(&full, w, h, FilterType::CatmullRom), corner as f32 * 2.0)
    };
    let handle = HALVES.with(|c| c.borrow_mut().entry(wallpaper).or_insert_with(make).clone());
    paint(width as f32, height as f32, move |r, b, _, _| r.draw_image(Image::new(handle.clone()).opacity(motion::opacity()), b, Rectangle::INFINITE))
}

/// 지금 고른 배경. 바꾸면 겹쳐 넘어간다
pub fn scene<'a>(wallpaper: Wallpaper, dark: bool, width: u32, height: u32, corner: u32) -> El<'a> {
    Element::new(Scene { key: (wallpaper, dark, width, height, corner) })
}

struct Scene {
    key: Key,
}

struct Shown {
    now: Key,
    was: Key,
    turn: Animation,
}

impl<M> Widget<M, Theme, iced::Renderer> for Scene {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Shown>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Shown { now: self.key, was: self.key, turn: Animation::new(1.0, 1.0, preset::SCENE) })
    }

    fn diff(&self, tree: &mut Tree) {
        let shown = tree.state.downcast_mut::<Shown>();
        if shown.now != self.key {
            (shown.was, shown.now, shown.turn) = (shown.now, self.key, Animation::new(0.0, 1.0, preset::SCENE));
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.key.2 as f32), Length::Fixed(self.key.3 as f32))
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.key.2 as f32, self.key.3 as f32))
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, _: Layout<'_>, _: mouse::Cursor, _: &iced::Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        let turning = motion::enabled() && !tree.state.downcast_ref::<Shown>().turn.is_done(Instant::now());
        if turning && matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let shown = tree.state.downcast_ref::<Shown>();
        let t = if motion::enabled() { shown.turn.value(Instant::now()) as f32 } else { 1.0 };
        let mut draw = |key, a: f32| r.draw_image(Image::new(picture(key)).opacity(a * motion::opacity()), layout.bounds(), Rectangle::INFINITE);
        if t < 1.0 {
            draw(shown.was, 1.0);
        }
        draw(shown.now, t);
    }
}

#[test]
fn sizes_and_bars() {
    assert_eq!([3 * GB / 10, GB, 401 * GB, 1000 * GB, 1500 * GB].map(size), ["0.3GB", "1GB", "401GB", "1TB", "1500GB"]);
    let parts: Vec<Part> = [3 * GB / 10, 598 * GB, GB, 401 * GB].map(|bytes| Part { name: String::new(), bytes, kind: Kind::Data }).into();
    let w = widths(&parts, 564.0);
    assert!((w.iter().sum::<f32>() + 6.0 - 564.0).abs() < 0.1 && w[0] == 5.0 && w[2] == 5.0, "{w:?}");
    assert_eq!(widths(&[], 100.0), Vec::<f32>::new());
}
