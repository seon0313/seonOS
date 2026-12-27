//! 레이어(독, 제어센터 …) 안에서 실제로 보이는 반투명 판의 모양.
//!
//! 독처럼 크기가 계속 바뀌는 판은 레이어 표면을 넉넉히 만들어 두고, 그 안에서 판이 어디 있는지를 매 프레임 알려준다.
//! 컴포지터는 판 모양대로 뒤를 흐리게 하고 그림자를 그리고, 판 밖의 클릭은 아래 창으로 보낸다.
//! 좌표는 레이어 표면의 왼쪽 위 기준 논리 픽셀.

use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64 && y >= self.y as f64 && x < (self.x + self.w) as f64 && y < (self.y + self.h) as f64
    }
}

/// 그림자 종류 (값은 seon-theme 팔레트)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    /// 메뉴, 제어센터
    Float,
    Dock,
    /// 독 이름표
    Tip,
    /// 그림자 없음 (로그인 화면의 비밀번호 칸)
    None,
    /// 창 (설치 앱)
    Window,
}

/// 재질 판 하나: 뒤 블러 + 그림자
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub rect: Rect,
    pub radius: f32,
    pub shade: Shade,
    /// 그림자가 떠 있는 것(Float) 쪽으로 간 정도, 0..1 (독이 런처로 자라는 동안)
    pub lift: f32,
    /// 투명도 (셸 UI 가 스스로 옅어질 때 블러와 그림자도 함께)
    pub alpha: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// 마우스를 받는 곳
    pub input: Vec<Rect>,
    pub plates: Vec<Plate>,
}

/// `x,y,w,h;… <TAB> x,y,w,h,r,종류,뜬 정도,투명도;…`
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for r in &self.input {
            write!(f, "{},{},{},{};", r.x, r.y, r.w, r.h)?;
        }
        write!(f, "\t")?;
        for Plate { rect: r, radius, shade, lift, alpha } in &self.plates {
            write!(f, "{},{},{},{},{radius},{},{lift},{alpha};", r.x, r.y, r.w, r.h, *shade as u8)?;
        }
        Ok(())
    }
}

impl Shape {
    pub fn parse(s: &str) -> Option<Self> {
        let (input, plates) = s.split_once('\t')?;
        let numbers = |s: &str| s.split(',').map(|v| v.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<Vec<f32>>>();
        let input = input.split_terminator(';').map(|r| match numbers(r)?[..] {
            [x, y, w, h] => Some(Rect::new(x, y, w, h)),
            _ => None,
        });
        let plates = plates.split_terminator(';').map(|p| match numbers(p)?[..] {
            [x, y, w, h, radius, shade, lift, alpha] => {
                let shade = [Shade::Float, Shade::Dock, Shade::Tip, Shade::None, Shade::Window].into_iter().find(|s| *s as u8 as f32 == shade)?;
                Some(Plate { rect: Rect::new(x, y, w, h), radius, shade, lift, alpha })
            }
            _ => None,
        });
        Some(Self { input: input.collect::<Option<_>>()?, plates: plates.collect::<Option<_>>()? })
    }
}
