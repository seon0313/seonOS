//! 순수 이징 함수. 입력 t 는 0..=1 로 잘라서 쓴다.
//! 이름 규칙: in = 천천히 시작, out = 천천히 끝남, in_out = 둘 다.

pub fn linear(t: f64) -> f64 {
    t.clamp(0.0, 1.0)
}

pub fn ease_out_quad(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(2)
}

pub fn ease_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// 시작은 빠르고 끝이 길게 감속. 역동적인 느낌의 기본값
pub fn ease_out_quint(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(5)
}

/// 가장 강한 감속. 큰 이동(워크스페이스 전환 등)에 적합
pub fn ease_out_expo(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 { 1.0 } else { 1.0 - 2f64.powf(-10.0 * t) }
}

pub fn ease_in_cubic(t: f64) -> f64 {
    t.clamp(0.0, 1.0).powi(3)
}

pub fn ease_in_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t.powi(3) } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` 와 같은 곡선.
/// 오버슈트를 막기 위해 y1, y2 는 0..=1 로 제한한다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

impl CubicBezier {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }

    pub fn ease(&self, t: f64) -> f64 {
        let x = t.clamp(0.0, 1.0);
        if x == 0.0 || x == 1.0 {
            return x;
        }
        let s = self.solve_x(x);
        bezier(s, self.y1.clamp(0.0, 1.0), self.y2.clamp(0.0, 1.0))
    }

    /// x(s) = x 가 되는 매개변수 s 찾기 (뉴턴법, 실패 시 이분법)
    fn solve_x(&self, x: f64) -> f64 {
        let mut s = x;
        for _ in 0..8 {
            let err = bezier(s, self.x1, self.x2) - x;
            if err.abs() < 1e-7 {
                return s;
            }
            let d = bezier_deriv(s, self.x1, self.x2);
            if d.abs() < 1e-6 {
                break;
            }
            s -= err / d;
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        s = x;
        for _ in 0..40 {
            if bezier(s, self.x1, self.x2) < x { lo = s } else { hi = s }
            s = (lo + hi) / 2.0;
        }
        s
    }
}

/// 양 끝점이 0, 1 인 1차원 3차 베지어
fn bezier(s: f64, p1: f64, p2: f64) -> f64 {
    let u = 1.0 - s;
    3.0 * u * u * s * p1 + 3.0 * u * s * s * p2 + s * s * s
}

fn bezier_deriv(s: f64, p1: f64, p2: f64) -> f64 {
    let u = 1.0 - s;
    3.0 * u * u * p1 + 6.0 * u * s * (p2 - p1) + 3.0 * s * s * (1.0 - p2)
}
