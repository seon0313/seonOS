//! 처음 움직임의 때: 배경만 → Welcome 이 써진다 → 잠깐 머문다 → 창으로 펼쳐진다 → 고르는 것들이 떠오른다.

use std::time::{Duration, Instant};

use seon_anim::easing::CubicBezier;
use seon_anim::preset::ms;
use seon_anim::Curve;
use seon_ui::motion;

use crate::ink;

const WRITE: Duration = ms(500);
const HOLD: Duration = ms(480);
/// 펼쳐지는 시간과, 그 뒤로 고르는 것들이 나올 때까지
const GROWING: Duration = ms(820);
const CHOICES: Duration = ms(480);
/// 창이 짙어지는 시간
const SEEN: Duration = ms(240);

/// 천천히 떠나서 길게 멈춘다. 창이 독으로 들어갈 때도 같은 곡선
pub const GROW: Curve = Curve::Custom(CubicBezier::new(0.42, 0.0, 0.1, 1.0));

#[derive(Clone, Copy, Debug)]
pub struct Intro {
    start: Option<Instant>,
}

impl Intro {
    /// 아직 배경뿐
    pub const WAITING: Intro = Intro { start: None };

    pub fn begin(now: Instant) -> Self {
        Self { start: Some(now) }
    }

    fn since(&self, at: Duration, now: Instant) -> Duration {
        match self.start {
            Some(_) if !motion::enabled() => Duration::MAX,
            Some(start) => now.saturating_duration_since(start + at),
            None => Duration::ZERO,
        }
    }

    fn part(&self, at: Duration, length: Duration, now: Instant) -> f64 {
        (self.since(at, now).as_secs_f64() / length.as_secs_f64()).min(1.0)
    }

    fn grow_at() -> Duration {
        WRITE + ink::duration() + HOLD
    }

    /// 다 쓴 데서 바로 펼친다
    pub fn skip(&mut self, now: Instant) {
        if self.start.is_some() && self.grown(now) == 0.0 {
            // Instant 는 아주 이른 때를 못 담을 수도 있다
            if let Some(start) = now.checked_sub(Self::grow_at()) {
                self.start = Some(start);
            }
        }
    }

    /// 쓰기 시작한 뒤로 지난 시간
    pub fn written(&self, now: Instant) -> Duration {
        self.since(WRITE, now)
    }

    /// 창으로 펼쳐진 정도
    pub fn grown(&self, now: Instant) -> f32 {
        GROW.apply(self.part(Self::grow_at(), GROWING, now)) as f32
    }

    /// 창의 진하기
    pub fn seen(&self, now: Instant) -> f32 {
        Curve::Standard.apply(self.part(Self::grow_at(), SEEN, now)) as f32
    }

    /// 고르는 것들이 떠오르기 시작하는 때
    pub fn choices(&self) -> Option<Instant> {
        self.start.map(|s| s + Self::grow_at() + CHOICES)
    }

    pub fn ready(&self, now: Instant) -> bool {
        self.start.is_some() && !self.since(Self::grow_at() + CHOICES, now).is_zero()
    }

    pub fn busy(&self, now: Instant) -> bool {
        self.start.is_some() && self.since(Self::grow_at() + GROWING, now) < ms(20)
    }
}

#[test]
fn order() {
    let t0 = Instant::now();
    let mut i = Intro::begin(t0);
    let grow = Intro::grow_at();
    assert!(i.written(t0 + ms(400)).is_zero() && i.seen(t0 + grow) == 0.0);
    assert!(i.grown(t0 + grow + ms(400)) > 0.3 && !i.ready(t0 + grow + ms(400)));
    assert!(i.ready(t0 + grow + ms(500)) && i.grown(t0 + grow + GROWING) == 1.0);
    // 쓰는 도중에 누르면 바로 펼친다. 펼치는 중에는 아무 일도 없다
    let now = t0 + Duration::from_secs(9);
    i = Intro::begin(now);
    i.skip(now + ms(700));
    assert!(i.grown(now + ms(701)) > 0.0 || i.seen(now + ms(720)) > 0.0);
    let grown = i.grown(now + ms(1000));
    i.skip(now + ms(1000));
    assert_eq!(i.grown(now + ms(1000)), grown);
}
