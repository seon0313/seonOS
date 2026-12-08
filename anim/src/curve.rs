//! 용도별 곡선. 새 곡선이 필요하면 여기에 변형을 추가.

use crate::easing::{self, CubicBezier};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear,
    /// 화면 안에서 움직이는 일반적인 변화 (크기, 위치, 색)
    Standard,
    /// 나타날 때: 빠르게 들어와서 부드럽게 멈춤
    Enter,
    /// 사라질 때: 천천히 출발해서 빠르게 빠짐
    Exit,
    /// 큰 움직임: 워크스페이스 전환, 런처 열기 등. 역동적
    Emphasized,
    Custom(CubicBezier),
}

const STANDARD: CubicBezier = CubicBezier::new(0.4, 0.0, 0.2, 1.0);
const ENTER: CubicBezier = CubicBezier::new(0.0, 0.0, 0.2, 1.0);
const EXIT: CubicBezier = CubicBezier::new(0.4, 0.0, 1.0, 1.0);
const EMPHASIZED: CubicBezier = CubicBezier::new(0.2, 0.0, 0.0, 1.0);

impl Curve {
    /// t: 진행률 0..1 → 출력 0..1
    pub fn apply(self, t: f64) -> f64 {
        match self {
            Curve::Linear => easing::linear(t),
            Curve::Standard => STANDARD.ease(t),
            Curve::Enter => ENTER.ease(t),
            Curve::Exit => EXIT.ease(t),
            Curve::Emphasized => EMPHASIZED.ease(t),
            Curve::Custom(b) => b.ease(t),
        }
    }
}
