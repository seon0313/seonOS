//! 부품 애니메이션: 0 ↔ 1 사이를 seon-anim 곡선으로 따라가는 값.
//! 설정에서 애니메이션을 끄면 `set_enabled(false)` → 모든 부품이 즉시 바뀐다.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use seon_anim::{preset, Animation, Preset};

static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// 호버·누름 (짧게)
pub const HOVER: Preset = preset::MICRO;
/// 켜짐/선택 (조금 길게: 스위치 손잡이 이동 등)
pub const TOGGLE: Preset = preset::MOVE;

#[derive(Clone, Copy, Debug)]
pub struct Tween {
    anim: Animation,
}

impl Tween {
    pub fn new(on: bool, preset: Preset) -> Self {
        let v = if on { 1.0 } else { 0.0 };
        Self { anim: Animation::new(v, v, preset) }
    }

    /// 목표 변경 (같으면 무시)
    pub fn set(&mut self, on: bool, now: Instant) {
        let to = if on { 1.0 } else { 0.0 };
        if self.anim.to != to {
            self.anim.retarget(to, now);
        }
    }

    pub fn get(&self, now: Instant) -> f32 {
        if enabled() { self.anim.value(now) as f32 } else { self.anim.to as f32 }
    }

    /// 아직 움직이는 중 (다음 프레임을 그려야 함)
    pub fn busy(&self, now: Instant) -> bool {
        enabled() && !self.anim.is_done(now)
    }
}
