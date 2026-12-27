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
//! | 갈아 끼우기 (글자·아이콘이 바뀔 때) | swap.rs | |
//! | 접었다 펴기 | reveal.rs, cap.rs | |
//! | 드나들고 순서가 바뀌는 목록 | rows.rs | |
//! | 화면 넘기기 | pages.rs | |
//! | 글자 단계 | text.rs | Display ~ Caption |
//! | 기다림 고리 | spinner.rs | |
//! | SVG 아이콘 (반투명 선이 정확한) | icon.rs | |
//!
//! 앱은 `.theme(|_| seon_ui::theme(mode))` 만 주면 부품들이 알아서 그 모드의 색을 쓴다.

pub mod button;
pub mod cap;
pub mod card;
pub mod chip;
pub mod field;
pub mod icon;
pub mod menu;
pub mod motion;
pub mod pages;
pub mod reveal;
pub mod rows;
pub mod segmented;
pub mod slider;
pub mod spinner;
pub mod surface;
pub mod swap;
pub mod switch;
pub mod text;

pub use button::{button, Kind};
pub use cap::cap;
pub use card::{card, row, section};
pub use chip::chip;
pub use field::field;
pub use icon::{gauge, glyph, icon};
pub use menu::{menu, menu_surface, Entry};
pub use pages::pages;
pub use reveal::{reveal, unroll};
pub use rows::rows;
pub use segmented::{segmented, segmented_on, segmented_wide};
pub use slider::slider;
pub use spinner::spinner;
pub use surface::{surface, Look, Phase, Surface};
pub use swap::swap;
pub use switch::switch;

pub use seon_theme::{radius, Mode, Palette, Rgba};

use iced::{Color, Theme};

/// 모드에 맞는 iced 테마. 모드가 바뀌면 부품의 색(`palette`)은 배경 그림과 같은 속도로 넘어간다
pub fn theme(mode: Mode) -> Theme {
    motion::set_mode(mode);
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

/// 지금 칠할 색들: 모드가 바뀌는 동안은 두 모드 사이, 덩어리째 나타나거나 사라지는 동안은 그만큼 옅게 (motion.rs)
pub fn palette(theme: &Theme) -> Palette {
    motion::palette(theme.extended_palette().is_dark)
}

/// 잘못됐음을 알리는 빨강
pub fn danger() -> Color {
    seon_theme::color::CLOSE.faded(motion::opacity()).into()
}

pub fn color(c: Rgba) -> Color {
    c.into()
}

/// 누를 수 있는 것 위의 상태 레이어: 호버·누름 정도에 맞춰 옅은 막을 덮는다 (재질 위에서도 보이는 회색)
pub fn touch(base: Color, s: &Phase) -> Color {
    over(base, seon_theme::color::TOUCH.alpha(0.16 + 0.10 * s.press).faded(motion::opacity()), s.hover.max(s.press))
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
