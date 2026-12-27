//! 독 위젯: 판 + 아이콘 + 실행 점 + 구분선 + 이름표를 그리고, 커서를 따라 커지게 한다.
//! 런처가 열리면 같은 판이 위로 자라고, 그 안은 launcher/ 가 그린다.
//!
//! 움직임은 전부 여기 `State` 에서: 화면을 그리기 직전(RedrawRequested)에 지금 모습(Frame)을 계산하고,
//! 그 모습 그대로 판 모양을 컴포지터에 알린 뒤(블러·그림자) 그린다. 움직이는 동안만 다음 프레임을 부탁한다.

use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::advanced::image::{Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{clipboard, input_method, mouse, renderer, Clipboard, InputMethod, Renderer as _, Shell};
use iced::{alignment, font, keyboard, window, Background, Border, Element, Event, Length, Point, Rectangle, Size, Theme};
use seon_anim::{preset, Animation};
use seon_ipc::{Plate, Rect, Shade, Shape};
use seon_theme::dock::{GAP, HEIGHT, MARGIN, PADDING, RADIUS};
use seon_ui::motion::{self, Tween};
use seon_ui::{alpha, color};

use seon_apps::pinned::LAUNCHER;
use crate::art::Art;
use crate::badge::Badge;
use crate::geometry::{apps, nearest, Frame, N};
use crate::launcher::{Act, Catalog, Launcher};

/// 표면 크기: 커진 아이콘과 이름표, 다 열린 런처까지 들어가게.
/// 열 때마다 크기를 바꾸면 그 사이 한두 프레임이 어긋나므로 늘 이 크기로 둔다 (빈 곳의 마우스는 아래 창으로 간다)
pub const WIDTH: f32 = 620.0;
pub const SURFACE_HEIGHT: f32 = 560.0;

/// 실행 점: 지름, 화면 아래에서 떨어진 거리, 진하기
const DOT: f32 = 4.0;
const DOT_BOTTOM: f32 = 8.0;
const DOT_ALPHA: f32 = 0.75;
const LINE_HEIGHT: f32 = 40.0;
/// 이름표: 높이, 좌우 여백, 모서리, 아이콘과의 간격
const TIP: f32 = 24.0;
const TIP_PADDING: f32 = 10.0;
const TIP_RADIUS: f32 = 8.0;
const TIP_GAP: f32 = 10.0;

/// 설치 앱의 자리 (시험할 때만 있다)
pub const SETUP: usize = N - 1;

pub type Renderer = iced::Renderer;
type Paragraph = <Renderer as text::Renderer>::Paragraph;

pub struct Bar<'a, M> {
    pub scale: f32,
    /// 뒤 블러가 켜져 있나 (꺼져 있으면 거의 불투명하게)
    pub blur: bool,
    /// 앱마다 창이 열려 있나
    pub running: [bool; N],
    /// 런처: 컴포지터가 정한 열림, 자랄 수 있는 높이, 앱 목록
    pub open: bool,
    pub room: f32,
    pub catalog: Arc<Catalog>,
    /// 설치 앱이 아이콘에 띄워 달라는 말풍선과 진행
    pub tag: &'a str,
    pub progress: Option<f32>,
    /// 독의 앱을 누름 / 런처를 열거나 닫아 달라 / 런처의 몇 번째 것을 열어 달라
    pub on_launch: fn(usize) -> M,
    pub on_open: fn(bool) -> M,
    pub on_run: fn(usize) -> M,
}

struct State {
    /// 커서 (쉬는 판의 왼쪽 끝이 0). 독 밖이면 None
    pointer: Option<f32>,
    pressed: Option<usize>,
    /// 들어오고 나갈 때: 이 모습에서 지금 목표로 부드럽게
    from: Frame,
    started: Option<Instant>,
    /// 지금 그릴 모습
    frame: Frame,
    /// 뒤 블러를 켜고 끄는 동안의 사이 재질
    glass: Tween,
    icons: Vec<(Image, Rectangle)>,
    art: Art,
    names: Vec<Paragraph>,
    launcher: Launcher,
    badge: Badge,
    /// 지금 판과 모서리
    plate: (Rectangle, f32),
    modifiers: keyboard::Modifiers,
}

impl State {
    fn target(&self) -> Frame {
        // 애니메이션을 끄면 커지지 않는다
        self.pointer.filter(|_| motion::enabled()).map_or(Frame::REST, Frame::at)
    }

    fn progress(&self, now: Instant) -> f32 {
        self.started.filter(|_| motion::enabled()).map_or(1.0, |s| Animation::starting_at(0.0, 1.0, preset::MICRO, s).value(now) as f32)
    }

    fn now(&self, now: Instant) -> Frame {
        self.from.lerp(self.target(), self.progress(now))
    }

    /// 커서가 들어오거나 나감: 지금 모습에서 이어서
    fn turn(&mut self, pointer: Option<f32>, now: Instant) {
        self.from = self.now(now);
        self.started = Some(now);
        self.pointer = pointer;
    }
}

/// 표면 안 좌표
pub struct Place {
    /// 쉬는 판의 왼쪽 끝
    x: f32,
    /// 화면 아래 끝
    pub bottom: f32,
    pub scale: f32,
}

impl Place {
    fn new(bounds: Rectangle, scale: f32) -> Self {
        Self { x: bounds.x + (bounds.width - Frame::REST.width()) / 2.0, bottom: bounds.y + bounds.height, scale }
    }
    pub fn center(&self) -> f32 {
        self.x + Frame::REST.width() / 2.0
    }
    /// 화면 픽셀에 맞춘다 (판과 선의 가장자리가 흐려지지 않게)
    pub fn snap(&self, v: f32) -> f32 {
        (v * self.scale).round() / self.scale
    }
    fn plate(&self, f: &Frame) -> Rectangle {
        let (left, right) = (self.snap(self.x + f.left), self.snap(self.x + f.left + f.width()));
        Rectangle { x: left, y: self.bottom - MARGIN - HEIGHT, width: right - left, height: HEIGHT }
    }
    fn icon(&self, f: &Frame, i: usize) -> Rectangle {
        let (x, size) = f.icon(i);
        Rectangle { x: self.x + x, y: self.bottom - MARGIN - PADDING - size, width: size, height: size }
    }
    fn tip(&self, f: &Frame, i: usize, text_width: f32) -> Rectangle {
        let icon = self.icon(f, i);
        let width = text_width + 2.0 * TIP_PADDING;
        Rectangle { x: self.snap(icon.center_x() - width / 2.0), y: self.snap(icon.y - TIP_GAP - TIP), width: self.snap(width), height: TIP }
    }
}

fn rect(r: Rectangle) -> Rect {
    Rect::new(r.x, r.y, r.width, r.height)
}

impl<M> Bar<'_, M> {
    /// 이름표를 보일 앱과 자리
    fn tip(&self, state: &State, place: &Place) -> Option<(usize, Rectangle)> {
        let i = nearest(state.pointer?);
        // 말풍선이 이름을 대신한다
        if i == SETUP && state.badge.shown() {
            return None;
        }
        Some((i, place.tip(&state.frame, i, state.names[i].min_bounds().width)))
    }

    /// 컴포지터에 알릴 모양
    fn shape(&self, state: &State, place: &Place) -> Shape {
        let (plate, radius) = state.plate;
        // 마우스를 받는 곳: 판(화면 끝까지) + 판 위로 솟은 아이콘 (사이 틈까지)
        let bar = Rect { h: plate.height + MARGIN, ..rect(plate) };
        let icons = (0..apps().len()).map(|i| {
            let r = place.icon(&state.frame, i);
            Rect::new(r.x - GAP / 2.0, r.y, r.width + GAP, r.height)
        });
        let mut plates = vec![Plate { rect: rect(plate), radius, shade: Shade::Dock, lift: state.launcher.grown(Instant::now()), alpha: 1.0 }];
        plates.extend(self.tip(state, place).map(|(_, r)| Plate { rect: rect(r), radius: TIP_RADIUS, shade: Shade::Tip, lift: 0.0, alpha: 1.0 }));
        plates.extend(state.badge.plate());
        Shape { input: std::iter::once(bar).chain(icons).collect(), plates }
    }
}

impl<M> Widget<M, Theme, Renderer> for Bar<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let name = |s: &str| {
            Paragraph::with_text(text::Text {
                content: s,
                bounds: Size::INFINITE,
                size: 12.0.into(),
                line_height: text::LineHeight::default(),
                font: seon_theme::font::weight(font::Weight::Medium),
                align_x: text::Alignment::Left,
                align_y: alignment::Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            })
        };
        tree::State::new(State {
            pointer: None,
            pressed: None,
            from: Frame::REST,
            started: None,
            frame: Frame::REST,
            glass: Tween::new(self.blur, motion::TOGGLE),
            icons: vec![],
            art: Art::new(),
            names: apps().iter().map(|a| name(a.name)).collect(),
            launcher: Launcher::new(),
            badge: Badge::default(),
            plate: Default::default(),
            modifiers: Default::default(),
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let place = Place::new(layout.bounds(), self.scale);
        let now = Instant::now();
        state.launcher.set_catalog(&self.catalog, now);
        if state.launcher.open != self.open {
            state.launcher.set_open(self.open, self.room, now);
            // 열려 있는 동안 독의 아이콘은 커지지 않는다
            if self.open && state.pointer.is_some() {
                state.turn(None, now);
            }
            shell.request_redraw();
        }
        let icon_at = |state: &State| {
            let p = cursor.position()?;
            (0..apps().len()).find(|&i| place.icon(&state.frame, i).contains(p))
        };
        let act = match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if state.launcher.shown(now) {
                    let at = state.launcher.locate(&place, *position);
                    state.launcher.hover(Some(at), now);
                } else {
                    let u = Some((position.x - place.x).clamp(0.0, Frame::REST.width()));
                    if state.pointer.is_none() {
                        state.turn(u, now);
                    } else {
                        state.pointer = u;
                    }
                }
                shell.request_redraw();
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.launcher.hover(None, now);
                state.turn(None, now);
                state.pressed = None;
                shell.request_redraw();
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.pressed = icon_at(state);
                shell.request_redraw();
                state.launcher.button(true, now)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let act = state.launcher.button(false, now);
                if let Some(i) = state.pressed.take().filter(|i| icon_at(state) == Some(*i)) {
                    if i == LAUNCHER {
                        shell.publish((self.on_open)(!self.open));
                    } else {
                        shell.publish((self.on_launch)(i));
                        if self.open {
                            shell.publish((self.on_open)(false));
                        }
                    }
                }
                shell.request_redraw();
                act
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if self.open => {
                match delta {
                    // 휠 한 칸에 반 줄 남짓
                    mouse::ScrollDelta::Lines { y, .. } => state.launcher.wheel(-y * 60.0, true, now),
                    mouse::ScrollDelta::Pixels { y, .. } => state.launcher.wheel(-y / self.scale, false, now),
                }
                shell.request_redraw();
                None
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.modifiers = *m;
                None
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, text, modifiers, .. }) if self.open => {
                shell.request_redraw();
                if modifiers.control() && key.as_ref() == keyboard::Key::Character("v") {
                    if let Some(text) = clipboard.read(clipboard::Kind::Standard) {
                        state.launcher.insert(text.trim());
                    }
                    None
                } else {
                    state.launcher.key(key, *modifiers, text.as_deref(), now)
                }
            }
            Event::InputMethod(event) if self.open => {
                match event {
                    input_method::Event::Preedit(text, _) => state.launcher.compose(text),
                    input_method::Event::Commit(text) => state.launcher.insert(text),
                    input_method::Event::Closed => state.launcher.compose(""),
                    input_method::Event::Opened => {}
                }
                // 한 번에 여러 소식이 오므로 다 온 뒤 그릴 때 찾는다
                shell.request_redraw();
                None
            }
            Event::Window(window::Event::RedrawRequested(_)) => {
                state.launcher.refresh(now);
                // 런처가 다 닫힌 뒤에도 커서가 독 위에 있으면 다시 커진다
                if !state.launcher.shown(now) && state.pointer.is_none() {
                    if let Some(p) = cursor.position().filter(|p| place.plate(&Frame::REST).contains(*p)) {
                        state.turn(Some(p.x - place.x), now);
                    }
                }
                state.frame = state.now(now);
                state.icons = (0..apps().len())
                    .map(|i| {
                        let r = place.icon(&state.frame, i);
                        state.art.icon(i, state.pressed == Some(i), r.x, r.y, r.width, self.scale)
                    })
                    .collect();
                state.art.trim();
                state.plate = state.launcher.plate(&place, place.plate(&state.frame), RADIUS, now);
                state.launcher.prepare(&place, now);
                if apps().len() > SETUP {
                    // 말풍선 자리에 런처의 찾기 칸이 온다
                    let tag = if self.open { "" } else { self.tag };
                    state.badge.prepare(tag, self.progress, place.icon(&state.frame, SETUP), &place, now);
                }
                seon_ipc::client::set_shape("seon-dock", self.shape(state, &place));
                state.glass.set(self.blur, now);
                let growing = state.started.is_some_and(|s| now.duration_since(s) < preset::MICRO.duration + Duration::from_millis(1)) && motion::enabled();
                if growing || state.launcher.busy(now) || state.glass.busy(now) || state.badge.busy(now) || motion::mode_busy(now) {
                    shell.request_redraw();
                } else if let Some(at) = state.launcher.next_blink(now) {
                    shell.request_redraw_at(at);
                }
                None
            }
            _ => None,
        };
        // 닫혀 있을 때도 켜 두어야, 단축키로 열자마자 친 글자부터 조합된다
        shell.request_input_method(&InputMethod::Enabled::<&str> {
            cursor: state.launcher.caret(&place),
            purpose: input_method::Purpose::Normal,
            preedit: None,
        });
        match act {
            Some(Act::Copy(text)) => {
                // 곧 키보드를 놓으므로 직접 넣지 않고 컴포지터에 맡긴다
                seon_ipc::client::send(seon_ipc::Request::Copy(text));
                shell.publish((self.on_open)(false));
            }
            Some(Act::Run(item)) => {
                shell.publish((self.on_run)(item));
                shell.publish((self.on_open)(false));
            }
            Some(Act::Close) => shell.publish((self.on_open)(false)),
            None => {}
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        let place = Place::new(layout.bounds(), self.scale);
        if cursor.position().is_some_and(|p| state.launcher.over_field(&place, p)) {
            return mouse::Interaction::Text;
        }
        mouse::Interaction::default()
    }

    fn draw(&self, tree: &Tree, r: &mut Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let state = tree.state.downcast_ref::<State>();
        let place = Place::new(layout.bounds(), self.scale);
        let p = seon_ui::palette(theme);
        let quad = |bounds: Rectangle, border: Border| renderer::Quad { bounds, border, ..Default::default() };
        let hairline = |radius: f32, material| Border { radius: radius.into(), width: 1.0, color: seon_ui::edge(material, &p) };
        let glass = state.glass.get(Instant::now());
        let (material, strong) = (p.material_solid.mix(p.material, glass), p.material_solid.mix(p.material_strong, glass));

        let (plate, radius) = state.plate;
        let body = material.mix(strong, state.launcher.grown(Instant::now()));
        r.fill_quad(quad(plate, hairline(radius, body)), Background::Color(color(body)));
        state.launcher.draw(r, &p, plate);
        for x in state.frame.separators() {
            let line = Rectangle { x: place.snap(place.x + x), y: place.bottom - MARGIN - HEIGHT / 2.0 - LINE_HEIGHT / 2.0, width: 1.0, height: LINE_HEIGHT };
            r.fill_quad(quad(line, Border::default()), Background::Color(color(p.separator)));
        }
        for (image, bounds) in &state.icons {
            r.draw_image(image.clone(), *bounds, *viewport);
        }
        state.badge.draw_progress(r);
        for i in (0..apps().len()).filter(|&i| self.running[i]) {
            let icon = place.icon(&state.frame, i);
            let dot = Rectangle { x: icon.center_x() - DOT / 2.0, y: place.bottom - DOT_BOTTOM - DOT, width: DOT, height: DOT };
            r.fill_quad(quad(dot, Border { radius: (DOT / 2.0).into(), ..Default::default() }), Background::Color(alpha(color(p.on_surface), DOT_ALPHA)));
        }
        if let Some((i, tip)) = self.tip(state, &place) {
            r.fill_quad(quad(tip, hairline(TIP_RADIUS, strong)), Background::Color(color(strong)));
            let text = state.names[i].min_bounds();
            let at = Point::new(tip.center_x() - text.width / 2.0, tip.center_y() - text.height / 2.0);
            r.fill_paragraph(&state.names[i], at, color(p.on_surface), *viewport);
        }
        state.badge.draw_tag(r, &p, strong, *viewport);
    }
}

impl<'a, M: 'a> From<Bar<'a, M>> for Element<'a, M> {
    fn from(bar: Bar<'a, M>) -> Self {
        Element::new(bar)
    }
}
