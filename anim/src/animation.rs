//! 시간 기반 트윈: from 에서 to 까지 정해진 시간 동안 이동.

use std::time::{Duration, Instant};

use crate::{lerp, Curve, Preset};

#[derive(Clone, Copy, Debug)]
pub struct Animation {
    pub from: f64,
    pub to: f64,
    pub start: Instant,
    pub duration: Duration,
    pub curve: Curve,
}

impl Animation {
    /// 지금부터 시작
    pub fn new(from: f64, to: f64, preset: Preset) -> Self {
        Self::starting_at(from, to, preset, Instant::now())
    }

    pub fn starting_at(from: f64, to: f64, preset: Preset, start: Instant) -> Self {
        Self { from, to, start, duration: preset.duration, curve: preset.curve }
    }

    /// 진행률 0..1 (곡선 적용 전)
    pub fn progress(&self, now: Instant) -> f64 {
        if self.duration.is_zero() {
            return 1.0;
        }
        let elapsed = now.saturating_duration_since(self.start);
        (elapsed.as_secs_f64() / self.duration.as_secs_f64()).min(1.0)
    }

    /// 현재 값
    pub fn value(&self, now: Instant) -> f64 {
        match self.progress(now) {
            t if t >= 1.0 => self.to, // 계산 오차 없이 정확히 도착
            t => lerp(self.from, self.to, self.curve.apply(t)),
        }
    }

    pub fn is_done(&self, now: Instant) -> bool {
        self.progress(now) >= 1.0
    }

    /// 도중에 목표가 바뀔 때: 현재 값에서 새 목표로 다시 시작 (끊김 없이)
    pub fn retarget(&mut self, to: f64, now: Instant) {
        self.from = self.value(now);
        self.to = to;
        self.start = now;
    }
}
