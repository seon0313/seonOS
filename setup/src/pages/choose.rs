//! 첫 화면: 손글씨 아래에 Try seonOS 와 seonOS 설치.

use iced::widget::{column, container, row, stack, Space};
use iced::{Alignment, Length, Padding, Rectangle};
use seon_anim::preset::ms;
use seon_config::{ButtonSide, Mode};
use seon_icons::Glyph;
use seon_theme::Rgba;
use seon_ui::{color, glyph, surface, Look};

use crate::app::Page;
use crate::ink::welcome;
use crate::look::{body, say, tint, touched, Shade, W};
use crate::parts::{at, block, inside, page, paint, plain, scene, windows_mark, El};
use crate::wrap::rise;
use crate::{Message, Setup};

const PICTURE: (u32, u32) = (300, 188);
pub const LOGO: &str = include_str!("../../../settings/assets/logo.svg");

pub fn view(s: &Setup) -> El<'_> {
    let since = s.intro.choices();
    let card = |picture: El<'static>, title, hint, on| {
        let text = column![say(title, 17.0, W::Bold), body(hint).line_height(1.5).hint()].spacing(3).padding([0, 4]);
        surface(column![picture, text].spacing(14), |p, s| Look::new(touched(color(tint().card), s.hover, s.press), color(p.on_surface)).radius(22.0).outline(1.0, color(p.hairline)))
            .on_press(on)
            .padding(Padding { top: 17.0, bottom: 19.0, left: 16.0, right: 16.0 })
            .width(332)
    };
    let choices = row![
        rise(card(desktop(s), "Try seonOS", "설치하지 않고 USB에서 seonOS를 실행합니다.", Message::Try), since, ms(60)),
        rise(card(login(s), "seonOS 설치", "이 컴퓨터의 디스크에 seonOS를 설치합니다.", Message::Go(Page::Wifi)), since, ms(120)),
    ];
    let off = container(rise(plain("시스템 종료", Message::End { restart: false }), since, ms(180))).center_x(Length::Fill);
    page([welcome(s.intro, s.config.scale as f32), at(88.0, 210.0, 684.0, choices.spacing(20)), at(0.0, 548.0, 860.0, off)])
}

fn picture(s: &Setup) -> El<'static> {
    scene(s.config.wallpaper, s.config.mode == Mode::Dark, PICTURE.0, PICTURE.1, 12)
}

/// 바탕화면의 작은 그림: 상단바, 창, 독
fn desktop(s: &Setup) -> El<'static> {
    const DOCK: [Rgba; 7] = [
        Rgba(0x46, 0x56, 0xa8, 1.0),
        Rgba(0x26, 0x28, 0x2e, 1.0),
        Rgba(0x3b, 0x74, 0xdc, 1.0),
        Rgba(0xf7, 0xf7, 0xf9, 1.0),
        Rgba(0xec, 0xa2, 0x3a, 1.0),
        Rgba(0x9c, 0xc7, 0xe6, 1.0),
        Rgba(0xdc, 0xde, 0xe4, 1.0),
    ];
    let window = Rectangle { x: 58.0, y: 32.0, width: 184.0, height: 106.0 };
    let left = s.config.buttons == ButtonSide::Left;
    let shapes = paint(300, 188.0, move |r, b, p, _| {
        use iced::advanced::Renderer;
        let k = seon_ui::motion::opacity();
        // 위쪽 모서리만 그림을 따라 둥글게
        let top = iced::Border { radius: iced::border::Radius::default().top(12), ..Default::default() };
        r.fill_quad(iced::advanced::renderer::Quad { bounds: inside(b, 0.0, 0.0, 300.0, 9.0), border: top, ..Default::default() }, iced::Background::Color(color(p.material)));
        block(r, inside(b, 5.0, 3.0, 22.0, 3.0), 2.0, p.on_surface.faded(0.75), None);
        block(r, inside(b, 261.0, 3.0, 34.0, 3.0), 2.0, p.on_surface.faded(0.75), None);

        let shadow = iced::Shadow { color: iced::Color { a: 0.25 * k, ..iced::Color::BLACK }, offset: iced::Vector::new(0.0, 6.0), blur_radius: 18.0 };
        let at = inside(b, window.x, window.y, window.width, window.height);
        r.fill_quad(iced::advanced::renderer::Quad { bounds: at, border: iced::border::rounded(7), shadow, ..Default::default() }, iced::Background::Color(color(p.surface_1)));
        if left {
            use seon_theme::color::{CLOSE, MAXIMIZE, MINIMIZE};
            for (i, c) in [CLOSE, MINIMIZE, MAXIMIZE].into_iter().enumerate() {
                block(r, inside(at, 7.0 + 9.0 * i as f32, 7.0, 5.0, 5.0), 2.5, c.faded(k), None);
            }
        }
        let dock = inside(b, 90.0, 164.0, 120.0, 19.0);
        block(r, dock, 6.0, p.material, Some(p.hairline));
        for (i, c) in DOCK.into_iter().enumerate() {
            block(r, inside(dock, 5.5 + 16.0 * i as f32, 3.0, 13.0, 13.0), 3.5, c.faded(k), None);
        }
    });
    let marks = (!left).then(|| {
        let marks = row([Glyph::Minimize, Glyph::Square, Glyph::Close].map(|g| windows_mark(g, 23.0, 20.0)));
        let marks = container(marks).style(|t| container::Style { text_color: Some(color(seon_ui::palette(t).on_surface)), ..Default::default() });
        container(marks).padding(Padding { left: window.x + window.width - 69.0, top: window.y, ..Padding::ZERO })
    });
    stack![picture(s), shapes].push(marks).into()
}

/// 로그인 화면의 작은 그림
fn login(s: &Setup) -> El<'static> {
    let mode = s.config.mode;
    let field = paint(84, 16.0, move |r, b, _, _| {
        let k = seon_ui::motion::opacity();
        block(r, b.expand(1.0), 9.0, seon_theme::login::ink(mode).field.faded(k), Some(seon_theme::login::RING.faded(k)));
    });
    let logo = container(glyph(LOGO.into(), 46.0 * 1000.0 / 832.0, 46.0 * 1000.0 / 832.0)).style(|_| container::Style { text_color: Some(color(tint().ink)), ..Default::default() });
    // 로고 그림에는 둘레에 빈 곳이 있다
    let parts = column![Space::new().height(43.0), logo, Space::new().height(9.0), field].align_x(Alignment::Center);
    stack![picture(s), container(parts).center_x(PICTURE.0 as f32)].into()
}
