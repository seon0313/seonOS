//! seonOS 디자인 값. 출처는 `design/tokens.css` — 디자인을 바꾸면 여기도 같이 바꾼다.
//!
//! 방향: macOS (반투명 재질, 얇은 테두리, 본문 13, 신호등) + Material 3 (톤 색, 알약, 큰 카드)

pub mod palette;
mod shape;
pub use palette::{Palette, Shadow, Wallpaper};
pub use shape::superellipse_rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub f32);

impl Rgba {
    pub const fn alpha(self, a: f32) -> Self {
        Rgba(self.0, self.1, self.2, a)
    }
    /// SVG/CSS 용 "rgba(r,g,b,a)"
    pub fn css(self) -> String {
        format!("rgba({},{},{},{})", self.0, self.1, self.2, self.3)
    }
}

#[cfg(feature = "iced")]
impl From<Rgba> for iced::Color {
    fn from(c: Rgba) -> Self {
        iced::Color::from_rgba8(c.0, c.1, c.2, c.3)
    }
}

/// 어두운 / 밝은 모드
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

impl Mode {
    pub fn palette(self) -> &'static Palette {
        match self {
            Mode::Dark => &palette::DARK,
            Mode::Light => &palette::LIGHT,
        }
    }
}

/// 모드와 상관없는 색
pub mod color {
    use super::Rgba;
    // 신호등
    pub const CLOSE: Rgba = Rgba(0xff, 0x5f, 0x57, 1.0);
    pub const MINIMIZE: Rgba = Rgba(0xfe, 0xbc, 0x2e, 1.0);
    pub const MAXIMIZE: Rgba = Rgba(0x28, 0xc8, 0x40, 1.0);
}

/// 모서리 반경
pub mod radius {
    pub const XS: f32 = 6.0; // 칩, 작은 배지
    pub const SM: f32 = 10.0; // 메뉴 항목, 입력창
    pub const MD: f32 = 14.0; // 창, 메뉴
    pub const LG: f32 = 20.0; // 카드
    pub const XL: f32 = 28.0; // 런처, 다이얼로그
    pub const FULL: f32 = 999.0; // 버튼, 스위치 (알약)
}

/// 글꼴: Pretendard (한글 11,172자 전부 + 라틴). SIL OFL 1.1 — 앱에 넣어 배포 가능 (fonts/OFL.txt)
pub mod font {
    pub const FAMILY: &str = "Pretendard";
    /// 앱 바이너리에 넣어서 시스템에 글꼴이 없어도 똑같이 보이게 한다
    pub const FILES: &[&[u8]] = &[
        include_bytes!("../fonts/Pretendard-Regular.otf"),
        include_bytes!("../fonts/Pretendard-Medium.otf"),
        include_bytes!("../fonts/Pretendard-SemiBold.otf"),
        include_bytes!("../fonts/Pretendard-Bold.otf"),
    ];
    #[cfg(feature = "iced")]
    pub const DEFAULT: iced::Font = iced::Font::with_name(FAMILY);
    #[cfg(feature = "iced")]
    pub const fn weight(w: iced::font::Weight) -> iced::Font {
        iced::Font { weight: w, ..DEFAULT }
    }

    // 크기
    pub const CAPTION: f32 = 11.0;
    pub const BODY: f32 = 13.0;
    pub const TITLE: f32 = 15.0;
    pub const HEADLINE: f32 = 22.0;
}

/// 독 (컴포지터 블러도 같은 모양으로 잘라야 해서 여기 둔다)
pub mod dock {
    pub const ICON: f32 = 52.0;
    pub const PADDING: f32 = 14.0;
    pub const GAP: f32 = 10.0;
    pub const HEIGHT: f32 = ICON + 2.0 * PADDING;
    /// 높이의 절반 = 최대로 둥글게
    pub const RADIUS: f32 = HEIGHT / 2.0;
    /// 모서리 곡선 지수. 2 = 원호, 4 = 스쿼클. CSS superellipse(1.3) = 2^1.3
    pub const CORNER: f32 = 2.46;
}

/// 창 타이틀바
pub mod window {
    pub const TITLEBAR: i32 = 40;
    pub const RADIUS: f64 = 14.0;
    /// 신호등 지름과 간격
    pub const LIGHT: f64 = 12.0;
    pub const LIGHT_GAP: f64 = 8.0;
    pub const LIGHT_INSET: f64 = 14.0;
}
