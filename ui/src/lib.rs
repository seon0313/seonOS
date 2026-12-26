//! seonOS UI 부품. 모양은 `design/components.css` 와 같고, 색은 seon-theme 팔레트(어두움/밝음).
//!
//! | 부품 | 파일 | CSS |
//! |---|---|---|
//! | 상호작용 표면 (호버·누름·선택 애니메이션) | surface.rs | 상태 레이어 |
//! | 버튼 (채움, 톤, 외곽선, 텍스트) | button.rs | `.btn` |
//! | 세그먼트 | segmented.rs | `.segmented` |
//! | 스위치 | switch.rs | `.switch` |
//! | 칩 | chip.rs | `.chip` |
//! | 입력창 | field.rs | `.field` |
//! | 슬라이더 | slider.rs | `.slider` |
//! | 카드 + 행 | card.rs | `.card`, `.row` |
//! | 메뉴 | menu.rs | `.menu` |
//! | 글자 단계 | text.rs | Display ~ Caption |
//! | SVG 아이콘 (반투명 선이 정확한) | icon.rs | |
//!
//! 앱은 `.theme(|_| seon_ui::theme(mode))` 만 주면 부품들이 알아서 그 모드의 색을 쓴다.

pub mod button;
pub mod card;
pub mod chip;
pub mod field;
pub mod icon;
pub mod menu;
pub mod motion;
pub mod segmented;
pub mod slider;
pub mod surface;
pub mod switch;
pub mod text;

pub use button::{button, Kind};
pub use card::{card, row, section};
pub use chip::chip;
pub use field::field;
pub use icon::{glyph, icon};
pub use menu::{menu, menu_surface, Entry};
pub use segmented::{segmented, segmented_wide};
pub use slider::slider;
pub use surface::{surface, Look, Phase, Surface};
pub use switch::switch;

pub use seon_theme::{radius, Mode, Palette, Rgba};

use iced::{Color, Theme};

/// 모드에 맞는 iced 테마. 부품은 이 테마의 밝기로 팔레트를 고른다 (`palette`)
pub fn theme(mode: Mode) -> Theme {
    let p = mode.palette();
    Theme::custom(
        if mode == Mode::Dark { "seonOS 어두움" } else { "seonOS 밝음" },
        iced::theme::Palette {
            background: p.surface.into(),
            text: p.on_surface.into(),
            primary: p.primary.into(),
            success: seon_theme::color::MAXIMIZE.into(),
            warning: seon_theme::color::MINIMIZE.into(),
            danger: seon_theme::color::CLOSE.into(),
        },
    )
}

/// 테마 → 팔레트 (어두운 테마면 DARK)
pub fn palette(theme: &Theme) -> &'static Palette {
    if theme.extended_palette().is_dark { &seon_theme::palette::DARK } else { &seon_theme::palette::LIGHT }
}

pub fn color(c: Rgba) -> Color {
    c.into()
}

/// 누를 수 있는 것 위의 상태 레이어: 호버·누름 정도에 맞춰 옅은 막을 덮는다 (재질 위에서도 보이는 회색)
pub fn touch(base: Color, s: &Phase) -> Color {
    over(base, seon_theme::color::TOUCH.alpha(0.16 + 0.10 * s.press), s.hover.max(s.press))
}

/// 두 색 사이 (t = 0 → a, 1 → b)
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let l = |x: f32, y: f32| x + (y - x) * t;
    Color { r: l(a.r, b.r), g: l(a.g, b.g), b: l(a.b, b.b), a: l(a.a, b.a) }
}

/// 상태 레이어: base 위에 layer 를 t 만큼 덮은 색 (CSS 의 겹친 배경과 같음)
pub fn over(base: Color, layer: Rgba, t: f32) -> Color {
    let a = layer.3 * t;
    let l: Color = layer.into();
    let out_a = a + base.a * (1.0 - a);
    if out_a <= 0.0 {
        return Color::TRANSPARENT;
    }
    let ch = |top: f32, bottom: f32| (top * a + bottom * base.a * (1.0 - a)) / out_a;
    Color { r: ch(l.r, base.r), g: ch(l.g, base.g), b: ch(l.b, base.b), a: out_a }
}

/// 재질 판의 얇은 테두리: CSS 처럼 재질 위에 겹쳐 보이는 색 (iced 는 테두리 자리에 바탕을 칠하지 않는다)
pub fn edge(material: Rgba, p: &Palette) -> Color {
    over(material.into(), p.hairline, 1.0)
}

/// 색의 투명도만 바꿈
pub fn alpha(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}
