//! 배경화면 미리보기 한 칸: 둥근 그림 + 고른 것에 테두리 + 이름. 테두리는 부드럽게 옮겨 간다.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::widget::text;
use iced::{font, Background, Border, Color, Element, Event, Length, Point, Rectangle, Size, Theme};
use image::imageops::{self, FilterType};
use seon_anim::{Curve, Preset};
use seon_config::Wallpaper;
use seon_ui::motion::{self, Tween};
use seon_ui::{alpha, color, mix, palette};

/// 그림 높이와 모서리, 테두리(그림 밖 여백), 이름과의 간격
const HEIGHT: f32 = 100.0;
const RADIUS: f32 = 11.0;
const FRAME: f32 = 3.0;
const RING: f32 = 2.0;
const GAP: f32 = 7.0;
const SELECT: Preset = Preset { duration: Duration::from_millis(200), curve: Curve::Standard };

pub fn thumb<'a, M: Clone + 'a>(wallpaper: Wallpaper, selected: bool, msg: M) -> Element<'a, M> {
    let weight = if selected { font::Weight::Semibold } else { font::Weight::Medium };
    let name = text(wallpaper.name()).size(seon_theme::font::BODY).font(seon_theme::font::weight(weight)).line_height(1.35);
    Element::new(Thumb { wallpaper, selected, msg, name: name.into() })
}

struct Thumb<'a, M> {
    wallpaper: Wallpaper,
    selected: bool,
    msg: M,
    name: Element<'a, M>,
}

struct State {
    selected: Tween,
    hover: Tween,
    press: Tween,
    pressed: bool,
}

thread_local! {
    static CACHE: RefCell<HashMap<(Wallpaper, u32), Handle>> = RefCell::new(HashMap::new());
}

/// 칸에 꽉 차게 잘라 줄인 그림. 두 배 크기로 (HiDPI 에서도 또렷하게)
fn picture(wallpaper: Wallpaper, width: f32) -> Handle {
    let (w, h) = ((width * 2.0).round().max(1.0) as u32, (HEIGHT * 2.0) as u32);
    let load = || {
        let full = image::load_from_memory_with_format(wallpaper.thumb(), image::ImageFormat::Jpeg).map(|i| i.into_rgba8()).unwrap_or_default();
        let scale = (full.width() as f32 / w as f32).min(full.height() as f32 / h as f32);
        let (cw, ch) = ((w as f32 * scale) as u32, (h as f32 * scale) as u32);
        let crop = imageops::crop_imm(&full, (full.width() - cw) / 2, (full.height() - ch) / 2, cw, ch).to_image();
        let mut small = imageops::resize(&crop, w, h, FilterType::CatmullRom);
        round_corners(&mut small, RADIUS * 2.0);
        Handle::from_rgba(w, h, small.into_raw())
    };
    CACHE.with(|c| c.borrow_mut().entry((wallpaper, w)).or_insert_with(load).clone())
}

/// 모서리를 둥글게 비운다 (iced 의 그림 모서리 값은 그리는 방식에 따라 무시되기도 해서 그림에 직접)
fn round_corners(image: &mut image::RgbaImage, radius: f32) {
    let (w, h) = (image.width() as f32, image.height() as f32);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let (dx, dy) = ((radius - x).max(x - (w - radius)).max(0.0), (radius - y).max(y - (h - radius)).max(0.0));
        pixel[3] = ((radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
    }
}

impl<M: Clone> Widget<M, Theme, iced::Renderer> for Thumb<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            selected: Tween::new(self.selected, SELECT),
            hover: Tween::new(false, motion::HOVER),
            press: Tween::new(false, motion::HOVER),
            pressed: false,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.name)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.name));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        let width = limits.max().width;
        let name = self.name.as_widget_mut().layout(&mut tree.children[0], renderer, &limits.loose());
        let top = HEIGHT + 2.0 * FRAME + GAP;
        let size = Size::new(width, top + name.size().height);
        let x = (width - name.size().width) / 2.0;
        layout::Node::with_children(size, vec![name.move_to(Point::new(x, top))])
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &iced::Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        let state = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if std::mem::take(&mut state.pressed) && over => {
                shell.publish(self.msg.clone());
                shell.capture_event();
            }
            _ => {}
        }
        let now = Instant::now();
        state.selected.set(self.selected, now);
        state.hover.set(over, now);
        state.press.set(over && state.pressed, now);
        if state.selected.busy(now) || state.hover.busy(now) || state.press.busy(now) {
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, r: &mut iced::Renderer, theme: &Theme, _: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let state = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let p = palette(theme);
        let b = layout.bounds();
        let frame = Rectangle { height: HEIGHT + 2.0 * FRAME, ..b };
        let inner = frame.shrink(FRAME);
        let on = state.selected.get(now);

        r.draw_image(Image::new(picture(self.wallpaper, inner.width)), inner, *viewport);
        // 호버하면 살짝 밝게, 누르면 어둡게 (그림 위에만)
        let (hover, press) = (state.hover.get(now) * (1.0 - state.press.get(now)), state.press.get(now));
        r.with_layer(b, |r| {
            let quad = |bounds, border| renderer::Quad { bounds, border, ..Default::default() };
            let tint = if press > 0.0 { Color { a: 0.08 * press, ..Color::BLACK } } else { Color { a: 0.05 * hover, ..Color::WHITE } };
            r.fill_quad(quad(inner, Border { radius: RADIUS.into(), ..Default::default() }), Background::Color(tint));
            let ring = Border { radius: (RADIUS + FRAME).into(), width: RING, color: alpha(color(p.primary), on) };
            r.fill_quad(quad(frame, ring), Background::Color(Color::TRANSPARENT));
        });
        let style = renderer::Style { text_color: mix(color(p.on_surface_variant), color(p.on_surface), on) };
        self.name.as_widget().draw(&tree.children[0], r, theme, &style, layout.children().next().unwrap(), cursor, viewport);
    }

    fn mouse_interaction(&self, _: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &iced::Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}
