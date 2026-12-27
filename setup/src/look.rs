//! 설치 앱만 쓰는 색(팔레트에 없는 것)과 글자.

use iced::widget::text;
use iced::{font::Weight, Color};
use seon_theme::{Palette, Rgba};
use seon_ui::{color, motion};

pub use iced::font::Weight as W;

/// 반투명한 창 위에 놓이는 것들의 색
#[derive(Clone, Copy)]
pub struct Tint {
    /// 카드, 입력 칸
    pub card: Rgba,
    pub well: Rgba,
    /// 손글씨와 로고
    pub ink: Rgba,
    /// 지우는 것, 틀린 것: 글자 / 단추 / 단추의 글자
    pub bad: Rgba,
    pub erase: Rgba,
    pub on_erase: Rgba,
    /// 디스크 막대: Windows / 시작·복구 영역 / 자료 / seonOS
    pub windows: Rgba,
    pub system: Rgba,
    pub data: Rgba,
    pub seonos: Rgba,
}

const fn hex(v: u32) -> Rgba {
    Rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, 1.0)
}

const DARK: Tint = Tint {
    card: Rgba(255, 255, 255, 0.05),
    well: Rgba(255, 255, 255, 0.08),
    ink: hex(0xf1f2fa),
    bad: hex(0xff8f87),
    erase: hex(0xff766d),
    on_erase: hex(0x3a0603),
    windows: hex(0x7f86a3),
    system: hex(0x575b70),
    data: hex(0xa58a63),
    seonos: hex(0xb4c0ff),
};

const LIGHT: Tint = Tint {
    card: Rgba(255, 255, 255, 0.5),
    well: Rgba(27, 27, 33, 0.07),
    ink: hex(0x1b1b28),
    bad: hex(0xb3261e),
    erase: hex(0xb3261e),
    on_erase: hex(0xffffff),
    windows: hex(0x7c829d),
    system: hex(0xb3b6c6),
    data: hex(0xb89a6e),
    seonos: hex(0x4656a8),
};

/// 지금 칠할 색. 색 모드가 바뀌는 동안은 그 사이, 덩어리째 옅어지는 동안은 그만큼 옅게
pub fn tint() -> Tint {
    let (t, k) = (motion::lightness(), motion::opacity());
    let c = |a: Rgba, b: Rgba| a.mix(b, t).faded(k);
    let (a, b) = (DARK, LIGHT);
    Tint {
        card: c(a.card, b.card),
        well: c(a.well, b.well),
        ink: c(a.ink, b.ink),
        bad: c(a.bad, b.bad),
        erase: c(a.erase, b.erase),
        on_erase: c(a.on_erase, b.on_erase),
        windows: c(a.windows, b.windows),
        system: c(a.system, b.system),
        data: c(a.data, b.data),
        seonos: c(a.seonos, b.seonos),
    }
}

pub type Text<'a> = text::Text<'a>;

/// 글자. 색은 둘러싼 것을 따라간다
pub fn say<'a>(content: impl text::IntoFragment<'a>, size: f32, weight: Weight) -> Text<'a> {
    text(content).size(size).line_height(1.35).font(seon_theme::font::weight(weight))
}

pub fn body<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    say(content, 13.0, W::Normal)
}

pub trait Shade<'a> {
    fn shade(self, pick: fn(&Palette) -> Rgba) -> Self;
    /// 설명
    fn hint(self) -> Self;
    /// 더 흐린 것
    fn quiet(self) -> Self;
    fn bad(self) -> Self;
}

impl<'a> Shade<'a> for Text<'a> {
    fn shade(self, pick: fn(&Palette) -> Rgba) -> Self {
        self.style(move |t| text::Style { color: Some(color(pick(&seon_ui::palette(t)))) })
    }
    fn hint(self) -> Self {
        self.shade(|p| p.hint)
    }
    fn quiet(self) -> Self {
        self.shade(|p| p.on_surface_variant)
    }
    fn bad(self) -> Self {
        self.style(|_| text::Style { color: Some(color(tint().bad)) })
    }
}

/// 마우스를 올리면 살짝 밝게, 누르면 어둡게
pub fn touched(base: Color, hover: f32, press: f32) -> Color {
    let base = seon_ui::over(base, Rgba(255, 255, 255, 0.07 * motion::opacity()), hover * (1.0 - press));
    seon_ui::over(base, Rgba(0, 0, 0, 0.09 * motion::opacity()), press)
}

/// 지금 모드의 글자색 (지금 그리는 덩어리만큼 옅게)
pub fn on_surface(theme: &iced::Theme) -> Color {
    color(seon_ui::palette(theme).on_surface)
}
