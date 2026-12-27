//! 설치 앱의 창: 화면을 다 덮는 투명한 표면 안에 판 하나를 그린다. 움직임은 모두 여기서.
//!
//! - 처음: Welcome 이 있던 자리에서 알약이 나타나 창 크기로 펼쳐진다 (intro.rs 의 때)
//! - 독으로: 판이 독의 아이콘 자리로 줄어들며 사라진다. 다시 열면 그 자리에서 나온다
//! - 묻는 창: 화면 전체를 어둡게 하고 가운데에 올라온다
//!
//! 그릴 때마다 판의 자리를 컴포지터에 알린다 (블러, 그림자, 마우스를 받는 곳).

use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Background, Border, Element, Event, Length, Point, Rectangle, Size, Theme, Transformation, Vector};
use seon_anim::preset::{self, ms};
use seon_anim::{lerp, Animation, Curve, Preset};
use seon_ipc::{client, Plate, Rect, Shade, Shape};
use seon_theme::{dock, window::RADIUS};
use seon_ui::color;
use seon_ui::motion::{self, Tween};

use crate::intro::{Intro, GROW};
use crate::LAYER;

pub const WIDTH: f32 = 860.0;
pub const HEIGHT: f32 = 600.0;
/// 화면 한가운데보다 이만큼 위
const LIFT: f32 = 20.0;
/// 펼쳐지기 전의 알약
const PILL: Size = Size::new(620.0, 196.0);
/// 독에 들어갔을 때의 크기
const TINY: f32 = 0.05;
/// 묻는 창이 올라오는 거리
const RISE: f32 = 10.0;

const TUCK: Preset = Preset { duration: ms(520), curve: GROW };
const RETURN: Preset = Preset { duration: ms(420), curve: Curve::Emphasized };
/// 판과 내용이 옅어지고 짙어지는 때: (움직임, 늦추기)
type Fade = (Preset, Duration);
const PLATE_OUT: Fade = (Preset { duration: ms(180), curve: Curve::Standard }, ms(250));
const PLATE_IN: Fade = (Preset { duration: ms(120), curve: Curve::Enter }, ms(0));
const BODY_OUT: Fade = (Preset { duration: ms(220), curve: Curve::Standard }, ms(0));
const BODY_IN: Fade = (Preset { duration: ms(220), curve: Curve::Enter }, ms(140));

pub struct Stage<'a, M> {
    pub intro: Intro,
    /// 독에 들어가 있다
    pub docked: bool,
    /// 상단바와 독이 있다
    pub desk: bool,
    pub blur: bool,
    pub content: Element<'a, M>,
    /// 묻는 창. 사라지는 동안에도 그려야 하므로 늘 있다
    pub dialog: Element<'a, M>,
    pub asking: bool,
    /// 쓰는 동안 누르면
    pub on_skip: M,
}

struct State {
    /// 0 = 창, 1 = 독 안
    away: Animation,
    plate: Animation,
    body: Animation,
    ask: Animation,
    glass: Tween,
}

impl State {
    fn all(&self) -> [&Animation; 4] {
        [&self.away, &self.plate, &self.body, &self.ask]
    }
}

fn aim(anim: &mut Animation, to: f64, (preset, wait): Fade, now: Instant) {
    if anim.to != to {
        *anim = Animation::starting_at(value(anim, now) as f64, to, preset, now + wait);
    }
}

fn value(anim: &Animation, now: Instant) -> f32 {
    if motion::enabled() { anim.value(now) as f32 } else { anim.to as f32 }
}

impl<M> Stage<'_, M> {
    /// 창이 놓이는 자리
    fn frame(screen: Rectangle) -> Rectangle {
        let center = Point::new(screen.center_x(), screen.center_y() - LIFT);
        Rectangle { x: (center.x - WIDTH / 2.0).round(), y: (center.y - HEIGHT / 2.0).round(), width: WIDTH, height: HEIGHT }
    }

    /// 독으로 줄어드는 만큼
    fn flight(screen: Rectangle, away: f32) -> Transformation {
        let c = Self::frame(screen).center();
        let icon = Point::new(screen.center_x() + seon_apps::pinned::setup_center(), screen.y + screen.height - dock::MARGIN - dock::PADDING - dock::ICON / 2.0);
        let k = lerp(1.0, TINY as f64, away as f64) as f32;
        let at = c + (icon - c) * away;
        Transformation::translate(at.x - c.x * k, at.y - c.y * k) * Transformation::scale(k)
    }

    /// 지금 판: 자리, 모서리 (줄어들기 전의 좌표)
    fn plate(&self, screen: Rectangle, now: Instant) -> (Rectangle, f32) {
        let (frame, g) = (Self::frame(screen), self.intro.grown(now));
        let l = |a: f32, b: f32| a + (b - a) * g;
        let (w, h) = (l(PILL.width, WIDTH), l(PILL.height, HEIGHT));
        (Rectangle { x: frame.center_x() - w / 2.0, y: frame.center_y() - h / 2.0, width: w, height: h }, l(PILL.height / 2.0, RADIUS as f32))
    }
}

impl<M: Clone> Widget<M, Theme, iced::Renderer> for Stage<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let at = |on: bool| Animation::new(on as u8 as f64, on as u8 as f64, preset::MICRO);
        tree::State::new(State { away: at(self.docked), plate: at(!self.docked), body: at(!self.docked), ask: at(self.asking), glass: Tween::new(self.blur, motion::TOGGLE) })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::new(&self.dialog)]
    }

    fn diff(&self, tree: &mut Tree) {
        let (state, now) = (tree.state.downcast_mut::<State>(), Instant::now());
        let none = Duration::ZERO;
        if self.docked {
            aim(&mut state.away, 1.0, (TUCK, none), now);
            aim(&mut state.plate, 0.0, PLATE_OUT, now);
            aim(&mut state.body, 0.0, BODY_OUT, now);
        } else {
            aim(&mut state.away, 0.0, (RETURN, none), now);
            aim(&mut state.plate, 1.0, PLATE_IN, now);
            aim(&mut state.body, 1.0, BODY_IN, now);
        }
        aim(&mut state.ask, self.asking as u8 as f64, (if self.asking { preset::OPEN } else { preset::CLOSE }, none), now);
        tree.diff_children(&[&self.content, &self.dialog]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, r: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let screen = Rectangle::with_size(limits.max());
        let frame = Self::frame(screen);
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], r, &layout::Limits::new(Size::ZERO, frame.size()));
        let dialog = self.dialog.as_widget_mut().layout(&mut tree.children[1], r, &layout::Limits::new(Size::ZERO, frame.size()));
        let size = dialog.size();
        let at = Point::new((frame.center_x() - size.width / 2.0).round(), (frame.center_y() - size.height / 2.0).round());
        layout::Node::with_children(screen.size(), vec![content.move_to(frame.position()), dialog.move_to(at)])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &iced::Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout.child(0), r, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State>();
        let redraw = matches!(event, Event::Window(window::Event::RedrawRequested(_)));
        if redraw {
            state.glass.set(self.blur, now);
            let moving = motion::enabled() && state.all().iter().any(|a| !a.is_done(now));
            if moving || self.intro.busy(now) || state.glass.busy(now) || motion::mode_busy(now) {
                shell.request_redraw();
            }
        }
        if !self.intro.ready(now) && matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_))) {
            shell.publish(self.on_skip.clone());
            return;
        }
        let open = !self.docked && self.intro.ready(now);
        let away = mouse::Cursor::Unavailable;
        for (i, (child, on)) in [(&mut self.content, open && !self.asking), (&mut self.dialog, open && self.asking)].into_iter().enumerate() {
            // 안 보이거나 가려진 것은 마우스와 키보드를 받지 않는다. 떠난 것은 알아야 하므로 자리는 "없음" 으로
            let input = matches!(event, Event::Keyboard(_) | Event::InputMethod(_) | Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. }));
            if on || !input {
                child.as_widget_mut().update(&mut tree.children[i], event, layout.child(i), if on { cursor } else { away }, r, clipboard, shell, viewport);
            }
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let now = Instant::now();
        let state = tree.state.downcast_ref::<State>();
        let screen = layout.bounds();
        let away = value(&state.away, now);
        let place = Self::flight(screen, away);
        let (rect, radius) = self.plate(screen, now);
        let alpha = self.intro.seen(now) * value(&state.plate, now);

        let at = rect * place;
        let at = Rect::new(at.x, at.y, at.width, at.height);
        let all = Rect::new(screen.x, screen.y, screen.width, screen.height);
        // 독이 없을 때는 화면 어디를 눌러도 이 앱이 받는다
        let input = if self.docked { vec![] } else if !self.desk || self.asking { vec![all] } else { vec![at] };
        let plates = (alpha > 0.0).then_some(Plate { rect: at, radius: radius * place.scale_factor(), shade: Shade::Window, lift: 0.0, alpha });
        client::set_shape(LAYER, Shape { input, plates: plates.into_iter().collect() });

        let on = |i: usize, open: bool| if open { (cursor, layout.child(i)) } else { (mouse::Cursor::Unavailable, layout.child(i)) };
        r.with_transformation(place, |r| {
            if alpha > 0.0 {
                motion::faded(alpha, style, |_| {
                    let p = seon_ui::palette(theme);
                    let material = p.material_solid.mix(p.material_strong, state.glass.get(now));
                    let border = Border { radius: radius.into(), width: 1.0, color: seon_ui::edge(material, &p) };
                    r.fill_quad(renderer::Quad { bounds: rect, border, ..Default::default() }, Background::Color(color(material)));
                });
            }
            let body = value(&state.body, now);
            if body > 0.0 {
                let (cursor, layout) = on(0, !self.asking && !self.docked);
                motion::faded(body, style, |_| {
                    let style = renderer::Style { text_color: crate::look::on_surface(theme) };
                    self.content.as_widget().draw(&tree.children[0], r, theme, &style, layout, cursor, viewport);
                });
            }
        });

        let ask = value(&state.ask, now);
        if ask > 0.0 {
            r.with_layer(screen, |r| {
                motion::faded(ask, style, |_| {
                    let scrim = color(seon_ui::palette(theme).scrim);
                    r.fill_quad(renderer::Quad { bounds: screen, ..Default::default() }, Background::Color(scrim));
                    let (cursor, layout) = on(1, self.asking);
                    r.with_translation(Vector::new(0.0, (RISE * (1.0 - ask)).round()), |r| {
                        let style = renderer::Style { text_color: crate::look::on_surface(theme) };
                        self.dialog.as_widget().draw(&tree.children[1], r, theme, &style, layout, cursor, viewport);
                    });
                });
            });
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        if self.docked || !self.intro.ready(Instant::now()) {
            return mouse::Interaction::default();
        }
        let (i, child) = if self.asking { (1, &self.dialog) } else { (0, &self.content) };
        child.as_widget().mouse_interaction(&tree.children[i], layout.child(i), cursor, viewport, r)
    }
}

impl<'a, M: Clone + 'a> From<Stage<'a, M>> for Element<'a, M> {
    fn from(s: Stage<'a, M>) -> Self {
        Element::new(s)
    }
}
