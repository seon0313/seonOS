//! seonOS 디자인 값. 출처는 `design/tokens.css` — 디자인을 바꾸면 여기도 같이 바꾼다.
//!
//! 방향: macOS (반투명 재질, 얇은 테두리, 본문 13, 신호등) + Material 3 (톤 색, 알약, 큰 카드)

pub mod palette;
mod shape;
pub use palette::{Palette, Shadow};
pub use shape::superellipse_rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub f32);

impl Rgba {
    pub const fn alpha(self, a: f32) -> Self {
        Rgba(self.0, self.1, self.2, a)
    }
    /// 두 색 사이 (t = 0 → self, 1 → b)
    pub fn mix(self, b: Rgba, t: f32) -> Self {
        let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Rgba(l(self.0, b.0), l(self.1, b.1), l(self.2, b.2), self.3 + (b.3 - self.3) * t)
    }
    pub fn faded(self, k: f32) -> Self {
        self.alpha(self.3 * k)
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
    /// 키보드로 고른 단추의 테두리
    pub const FOCUS: Rgba = Rgba(0x84, 0x94, 0xea, 1.0);
    /// 호버·누름 막 (제어센터, 상단바). 투명도는 상태에 따라 0.16 / 0.26
    pub const TOUCH: Rgba = Rgba(140, 145, 175, 1.0);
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

/// 글꼴: 원티드 산스 (한글 11,172자 전부 + 라틴). SIL OFL 1.1 — 앱에 넣어 배포 가능 (fonts/OFL.txt)
///
/// 화면에서 살짝 두껍게 보이도록 가변 글꼴에서 450 / 550 / 650 / 750 굵기를 뽑아
/// Normal / Medium / Semibold / Bold 자리에 넣었다 (fonts/README.md). 앱은 평소처럼 네 굵기 이름만 쓰면 된다
pub mod font {
    pub const FAMILY: &str = "Wanted Sans";
    /// 앱 바이너리에 넣어서 시스템에 글꼴이 없어도 똑같이 보이게 한다
    pub const FILES: &[&[u8]] = &[
        include_bytes!("../fonts/WantedSans-Regular.ttf"),
        include_bytes!("../fonts/WantedSans-Medium.ttf"),
        include_bytes!("../fonts/WantedSans-SemiBold.ttf"),
        include_bytes!("../fonts/WantedSans-Bold.ttf"),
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

/// 독
pub mod dock {
    pub const ICON: f32 = 48.0;
    pub const PADDING: f32 = 8.0;
    pub const GAP: f32 = 8.0;
    pub const HEIGHT: f32 = ICON + 2.0 * PADDING;
    /// 구분선이 차지하는 폭 (선은 1px)
    pub const SEPARATOR: f32 = 2.0;
    pub const RADIUS: f32 = 20.0;
    /// 화면 아래와의 간격
    pub const MARGIN: f32 = 6.0;
    /// 커서 아래 아이콘이 커지는 정도와, 옆 아이콘까지 영향을 주는 거리
    pub const MAGNIFY: f32 = 0.45;
    pub const REACH: f32 = 140.0;
}

/// 확인 창 (재시동, 시스템 종료, 로그아웃)
pub mod dialog {
    pub const WIDTH: f32 = 340.0;
    pub const PADDING: f32 = 24.0;
    pub const RADIUS: f32 = 24.0;
    pub const ICON: f32 = 40.0;
    pub const ICON_GAP: f32 = 10.0;
    pub const BUTTON: f32 = 142.0;
    pub const BUTTON_GAP: f32 = 8.0;
    /// 화면 한가운데보다 이만큼 위
    pub const LIFT: f32 = 20.0;
}

/// 로그인 화면: 상자 없이 배경 위에 바로 (시트는 1440×900 기준)
pub mod login {
    use super::{Mode, Rgba};

    /// 시각과 로고 묶음의 위쪽 끝. 화면 높이에 대한 비율
    pub const TIME_TOP: f32 = 112.0 / 900.0;
    pub const NAME_TOP: f32 = 396.0 / 900.0;
    pub const DATE: f32 = 19.0;
    pub const TIME: f32 = 128.0;
    pub const LOGO: f32 = 76.0;
    pub const NAME: f32 = 17.0;
    pub const FIELD_WIDTH: f32 = 248.0;
    pub const FIELD_HEIGHT: f32 = 44.0;
    /// 비밀번호 칸 둘레의 테두리 (굵기 2)
    pub const RING: Rgba = Rgba(150, 160, 220, 0.75);

    /// 배경 위에 바로 놓이는 글자와 칸의 색
    pub struct Ink {
        pub text: Rgba,
        pub time: Rgba,
        /// 날짜, 알림
        pub soft: Rgba,
        pub field: Rgba,
    }

    pub const fn ink(mode: Mode) -> Ink {
        const W: Rgba = Rgba(255, 255, 255, 1.0);
        const K: Rgba = Rgba(27, 27, 40, 1.0);
        match mode {
            Mode::Dark => Ink { text: W.alpha(0.92), time: W.alpha(0.8), soft: W.alpha(0.72), field: W.alpha(0.12) },
            Mode::Light => Ink { text: K.alpha(0.86), time: K.alpha(0.7), soft: K.alpha(0.72), field: W.alpha(0.42) },
        }
    }
}

/// 런처: 독이 위로 자란 모습
pub mod launcher {
    pub const COLUMNS: usize = 6;
    pub const CELL: f32 = 92.0;
    pub const ICON: f32 = 52.0;
    /// 칸 안에서 아이콘 위 여백, 아이콘과 이름 사이
    pub const ICON_TOP: f32 = 9.0;
    pub const LABEL_GAP: f32 = 6.0;
    pub const LABEL_LINE: f32 = 17.0;
    pub const LABEL_WIDTH: f32 = 88.0;
    /// 판 안쪽 여백 (옆, 위)
    pub const PADDING: f32 = 12.0;
    /// 판 아래 끝에서 격자까지, 입력 칸까지
    pub const GRID_BOTTOM: f32 = 120.0;
    pub const FIELD_BOTTOM: f32 = 66.0;
    pub const FIELD: f32 = 44.0;
    /// 입력 칸과 고른 칸의 모서리
    pub const INNER_RADIUS: f32 = 14.0;
    pub const RADIUS: f32 = 24.0;
    pub const WIDTH: f32 = COLUMNS as f32 * CELL + 2.0 * PADDING;
    /// 이보다 많으면 굴려서 본다
    pub const MAX_ROWS: f32 = 4.3;
}

/// 제어센터
pub mod control {
    pub const WIDTH: f32 = 352.0;
    pub const PADDING: f32 = 10.0;
    /// 카드 사이 간격
    pub const GAP: f32 = 8.0;
    pub const RADIUS: f32 = 24.0;
    /// 안쪽 카드 모서리
    pub const CARD: f32 = 14.0;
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
