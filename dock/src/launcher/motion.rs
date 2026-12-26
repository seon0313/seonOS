//! 움직이는 값 하나. 목표가 도중에 바뀌면 지금 값에서 이어지고, 늦게 시작할 수도 있다.

use std::time::{Duration, Instant};

use seon_anim::{preset, Animation, Curve, Preset};
use seon_ui::motion::enabled;

const fn of(ms: u64, curve: Curve) -> Preset {
    Preset { duration: Duration::from_millis(ms), curve }
}

/// 판이 열리고 닫힘, 자리 옮기기, 고르기
pub const GROW: Preset = preset::EMPHASIZED;
pub const MOVE: Preset = preset::MOVE;
pub const PICK: Preset = preset::MICRO;
/// 열 때: 줄이 올라오며 떠오르기
pub const RISE: Preset = of(260, Curve::Enter);
pub const APPEAR: Preset = preset::OPEN;
/// 찾는 동안 새로 나타나고 사라지기
pub const ENTER: Preset = of(160, Curve::Enter);
pub const LEAVE: Preset = of(120, Curve::Exit);

pub const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[derive(Clone, Copy, Debug)]
pub struct Track {
    from: f32,
    to: f32,
    start: Instant,
    preset: Preset,
}

impl Track {
    pub fn at(v: f32) -> Self {
        Self { from: v, to: v, start: Instant::now(), preset: PICK }
    }

    pub fn to(&self) -> f32 {
        self.to
    }

    pub fn get(&self, now: Instant) -> f32 {
        if !enabled() || self.from == self.to {
            return self.to;
        }
        Animation::starting_at(self.from as f64, self.to as f64, self.preset, self.start).value(now) as f32
    }

    /// 지금 값에서 `to` 로. 이미 그리로 가는 중이면 그대로 둔다
    pub fn go(&mut self, to: f32, preset: Preset, delay: Duration, now: Instant) {
        if self.to != to {
            *self = Self { from: self.get(now), to, start: now + delay, preset };
        }
    }

    pub fn jump(&mut self, v: f32) {
        (self.from, self.to) = (v, v);
    }

    pub fn busy(&self, now: Instant) -> bool {
        enabled() && self.from != self.to && now < self.start + self.preset.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_back_never_jumps() {
        let now = Instant::now();
        let mut t = Track::at(0.0);
        t.go(1.0, APPEAR, ms(80), now);
        // 기다리는 동안은 그대로
        assert_eq!(t.get(now + ms(60)), 0.0);
        let mid = now + ms(150);
        let v = t.get(mid);
        assert!(v > 0.0 && v < 1.0);
        t.go(0.0, LEAVE, ms(0), mid);
        assert_eq!(t.get(mid), v);
        assert!(t.busy(mid) && !t.busy(mid + ms(130)));
        assert_eq!(t.get(mid + ms(130)), 0.0);
    }
}
