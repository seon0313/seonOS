//! 임계 감쇠 스프링: 오버슈트 없이 목표에 가장 빨리 수렴한다.
//! 속도를 기억하므로 드래그·스크롤처럼 목표가 계속 바뀌어도 움직임이 자연스럽게 이어진다.
//!
//! x(t) = to + (x0 + (v0 + w·x0)·t)·e^(-w·t),  x0 = from - to

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    from: f64,
    to: f64,
    velocity: f64,
    start: Instant,
    /// 고유 진동수. 클수록 빠름. 기본 18 ≈ 0.35초 안에 거의 도착
    pub omega: f64,
}

impl Spring {
    pub const DEFAULT_OMEGA: f64 = 18.0;

    pub fn new(from: f64, to: f64) -> Self {
        Self { from, to, velocity: 0.0, start: Instant::now(), omega: Self::DEFAULT_OMEGA }
    }

    pub fn value(&self, now: Instant) -> f64 {
        let (t, x0, w) = self.parts(now);
        self.to + (x0 + (self.velocity + w * x0) * t) * (-w * t).exp()
    }

    pub fn velocity(&self, now: Instant) -> f64 {
        let (t, x0, w) = self.parts(now);
        let v0 = self.velocity;
        (v0 - (v0 + w * x0) * w * t) * (-w * t).exp()
    }

    /// 목표 변경. 현재 위치와 속도를 이어받는다
    pub fn retarget(&mut self, to: f64, now: Instant) {
        self.velocity = self.velocity(now);
        self.from = self.value(now);
        self.to = to;
        self.start = now;
    }

    /// 목표에 충분히 가까워지면 끝 (픽셀 기준 0.01 이내, 거의 정지).
    /// 0..1 같은 작은 단위로 쓸 때는 직접 비교해서 판단
    pub fn is_done(&self, now: Instant) -> bool {
        (self.value(now) - self.to).abs() < 0.01 && self.velocity(now).abs() < 0.1
    }

    pub fn target(&self) -> f64 {
        self.to
    }

    fn parts(&self, now: Instant) -> (f64, f64, f64) {
        let t = now.saturating_duration_since(self.start).as_secs_f64();
        (t, self.from - self.to, self.omega)
    }

    /// 테스트·미리보기용: 시작 후 d 만큼 지난 시점
    pub fn at(&self, d: Duration) -> Instant {
        self.start + d
    }
}
