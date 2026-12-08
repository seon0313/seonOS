//! seonOS 공용 애니메이션.
//!
//! 원칙: 부드럽고, 단순하고, 역동적으로. 튕김(bounce/elastic)과 오버슈트는 쓰지 않는다.
//! 모든 곡선은 0 → 1 로 단조 증가하며 1 을 넘지 않는다.
//!
//!   easing    - 순수 이징 함수 (t: 0..1 → 0..1)
//!   curve     - 용도별 곡선 (Standard, Enter, Exit, Emphasized)
//!   preset    - 용도별 길이 + 곡선 묶음. 앱에서는 보통 이것만 쓰면 된다
//!   animation - 시간 기반 트윈 (from → to)
//!   spring    - 임계 감쇠 스프링. 도중에 목표가 바뀌어도 자연스럽게 이어짐 (드래그, 스크롤)
//!
//! ```
//! use seon_anim::{preset, Animation};
//! use std::time::Instant;
//!
//! let anim = Animation::new(0.0, 1.0, preset::OPEN);
//! let opacity = anim.value(Instant::now());
//! ```

pub mod animation;
pub mod curve;
pub mod easing;
pub mod preset;
pub mod spring;

pub use animation::Animation;
pub use curve::Curve;
pub use preset::Preset;
pub use spring::Spring;

/// a 와 b 사이 선형 보간. t = 0 이면 a, 1 이면 b
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
