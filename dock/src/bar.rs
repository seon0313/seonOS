//! 독 위젯: 판 + 아이콘 + 실행 점 + 구분선 + 이름표를 그리고, 커서를 따라 커지게 한다.
//!
//! 움직임은 전부 여기 `State` 에서: 화면을 그리기 직전(RedrawRequested)에 지금 모습(Frame)을 계산하고,
//! 그 모습 그대로 판 모양을 컴포지터에 알린 뒤(블러·그림자) 그린다. 움직이는 동안만 다음 프레임을 부탁한다.

use std::time::{Duration, Instant};

use iced::advanced::image::{Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{alignment, font, window, Background, Border, Element, Event, Length, Point, Rectangle, Size, Theme};
use seon_anim::{preset, Animation};
use seon_ipc::{Plate, Rect, Shade, Shape};
use seon_theme::dock::{GAP, HEIGHT, MARGIN, PADDING, RADIUS};
use seon_ui::motion::{self, Tween};
use seon_ui::{alpha, color};

use crate::apps::APPS;
use crate::art::Art;
use crate::geometry::{nearest, Frame, N};

/// 표면 크기: 커진 아이콘과 이름표까지 들어가게
pub const WIDTH: f32 = 540.0;
pub const SURFACE_HEIGHT: f32 = 130.0;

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

type Renderer = iced::Renderer;
type Paragraph = <Renderer as text::Renderer>::Paragraph;

pub struct Bar<M> {
    pub scale: f32,
    /// 뒤 블러가 켜져 있나 (꺼져 있으면 거의 불투명하게)
    pub blur: bool,
    /// 앱마다 창이 열려 있나
    pub running: [bool; N],
    pub on_launch: fn(usize) -> M,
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
struct Place {
    /// 쉬는 판의 왼쪽 끝
    x: f32,
    /// 화면 아래 끝
    bottom: f32,
    scale: f32,
}

impl Place {
    fn new(bounds: Rectangle, scale: f32) -> Self {
        Self { x: bounds.x + (bounds.width - Frame::REST.width()) / 2.0, bottom: bounds.y + bounds.height, scale }
    }
    /// 화면 픽셀에 맞춘다 (판과 선의 가장자리가 흐려지지 않게)
    fn snap(&self, v: f32) -> f32 {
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

impl<M> Bar<M> {
    /// 이름표를 보일 앱과 자리
    fn tip(&self, state: &State, place: &Place) -> Option<(usize, Rectangle)> {
        let i = nearest(state.pointer?);
        Some((i, place.tip(&state.frame, i, state.names[i].min_bounds().width)))
    }

    /// 컴포지터에 알릴 모양
    fn shape(&self, state: &State, place: &Place) -> Shape {
        let plate = place.plate(&state.frame);
        // 마우스를 받는 곳: 판(화면 끝까지) + 판 위로 솟은 아이콘 (사이 틈까지)
        let bar = Rect { h: HEIGHT + MARGIN, ..rect(plate) };
        let icons = (0..N).map(|i| {
            let r = place.icon(&state.frame, i);
            Rect::new(r.x - GAP / 2.0, r.y, r.width + GAP, r.height)
        });
        let mut plates = vec![Plate { rect: rect(plate), radius: RADIUS, shade: Shade::Dock }];
        plates.extend(self.tip(state, place).map(|(_, r)| Plate { rect: rect(r), radius: TIP_RADIUS, shade: Shade::Tip }));
        Shape { input: std::iter::once(bar).chain(icons).collect(), plates }
    }
}

impl<M> Widget<M, Theme, Renderer> for Bar<M> {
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
            names: APPS.iter().map(|a| name(a.name)).collect(),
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
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let place = Place::new(layout.bounds(), self.scale);
        let now = Instant::now();
        let icon_at = |state: &State| {
            let p = cursor.position()?;
            (0..N).find(|&i| place.icon(&state.frame, i).contains(p))
        };
        match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let u = Some((position.x - place.x).clamp(0.0, Frame::REST.width()));
                if state.pointer.is_none() {
                    state.turn(u, now);
                } else {
                    state.pointer = u;
                }
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.turn(None, now);
                state.pressed = None;
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.pressed = icon_at(state);
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(i) = state.pressed.take() {
                    if icon_at(state) == Some(i) {
                        shell.publish((self.on_launch)(i));
                    }
                }
                shell.request_redraw();
            }
            Event::Window(window::Event::RedrawRequested(_)) => {
                state.frame = state.now(now);
                state.icons = (0..N)
                    .map(|i| {
                        let r = place.icon(&state.frame, i);
                        state.art.icon(i, state.pressed == Some(i), r.x, r.y, r.width, self.scale)
                    })
                    .collect();
                state.art.trim();
                seon_ipc::client::set_shape("seon-dock", self.shape(state, &place));
                state.glass.set(self.blur, now);
                let growing = state.started.is_some_and(|s| now.duration_since(s) < preset::MICRO.duration + Duration::from_millis(1)) && motion::enabled();
                if growing || state.glass.busy(now) || motion::mode_busy(now) {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn draw(&self, tree: &Tree, r: &mut Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let state = tree.state.downcast_ref::<State>();
        let place = Place::new(layout.bounds(), self.scale);
        let p = seon_ui::palette(theme);
        let quad = |bounds: Rectangle, border: Border| renderer::Quad { bounds, border, ..Default::default() };
        let hairline = |radius: f32, material| Border { radius: radius.into(), width: 1.0, color: seon_ui::edge(material, &p) };
        let glass = state.glass.get(Instant::now());
        let (material, strong) = (p.material_solid.mix(p.material, glass), p.material_solid.mix(p.material_strong, glass));

        let plate = place.plate(&state.frame);
        r.fill_quad(quad(plate, hairline(RADIUS, material)), Background::Color(color(material)));
        for x in state.frame.separators() {
            let line = Rectangle { x: place.snap(place.x + x), y: plate.center_y() - LINE_HEIGHT / 2.0, width: 1.0, height: LINE_HEIGHT };
            r.fill_quad(quad(line, Border::default()), Background::Color(color(p.separator)));
        }
        for (image, bounds) in &state.icons {
            r.draw_image(image.clone(), *bounds, *viewport);
        }
        for i in (0..N).filter(|&i| self.running[i]) {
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
    }
}

impl<'a, M: 'a> From<Bar<M>> for Element<'a, M> {
    fn from(bar: Bar<M>) -> Self {
        Element::new(bar)
    }
}
