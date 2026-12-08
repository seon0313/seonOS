use std::time::{Duration, Instant};

use seon_anim::{easing, preset, Animation, Curve, Spring};

const CURVES: [Curve; 5] = [Curve::Linear, Curve::Standard, Curve::Enter, Curve::Exit, Curve::Emphasized];

#[test]
fn curves_start_at_0_end_at_1() {
    for c in CURVES {
        assert!(c.apply(0.0).abs() < 1e-9, "{c:?}");
        assert!((c.apply(1.0) - 1.0).abs() < 1e-9, "{c:?}");
    }
}

/// 튕김 금지: 모든 곡선은 단조 증가하고 0..1 을 벗어나지 않는다
#[test]
fn curves_are_monotonic_without_overshoot() {
    let fns: [fn(f64) -> f64; 6] = [
        easing::ease_out_quad,
        easing::ease_out_cubic,
        easing::ease_out_quint,
        easing::ease_out_expo,
        easing::ease_in_cubic,
        easing::ease_in_out_cubic,
    ];
    let mut prev = [0.0; 11];
    for i in 0..=1000 {
        let t = i as f64 / 1000.0;
        let vals: Vec<f64> = CURVES.iter().map(|c| c.apply(t)).chain(fns.iter().map(|f| f(t))).collect();
        for (j, v) in vals.iter().enumerate() {
            assert!((0.0..=1.0 + 1e-9).contains(v), "curve {j} out of range at t={t}: {v}");
            assert!(*v >= prev[j] - 1e-9, "curve {j} not monotonic at t={t}");
            prev[j] = *v;
        }
    }
}

#[test]
fn animation_reaches_target() {
    let start = Instant::now();
    let a = Animation::starting_at(10.0, 20.0, preset::OPEN, start);
    assert_eq!(a.value(start), 10.0);
    assert_eq!(a.value(start + preset::OPEN.duration), 20.0);
    assert!(a.is_done(start + preset::OPEN.duration));
}

#[test]
fn spring_never_overshoots() {
    let s = Spring::new(0.0, 100.0);
    for i in 0..200 {
        let v = s.value(s.at(Duration::from_millis(i * 5)));
        assert!(v <= 100.0 + 1e-9, "overshoot: {v}");
    }
    assert!(s.is_done(s.at(Duration::from_millis(800))));
}
