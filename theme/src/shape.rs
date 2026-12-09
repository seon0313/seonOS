//! 초타원(superellipse) 모서리. 원을 잘라 붙인 모서리보다 곡률이 부드럽게 이어진다.
//! 모서리 점: (cos^(2/n), sin^(2/n)) · r. n = 2 원호, n = 4 스쿼클.

use std::f32::consts::FRAC_PI_2;

/// w×h 사각형, 모서리 반경 r, 지수 n 의 SVG path (d 속성)
pub fn superellipse_rect(w: f32, h: f32, r: f32, n: f32) -> String {
    let r = r.min(w / 2.0).min(h / 2.0);
    const STEPS: usize = 12;
    let mut points = Vec::with_capacity(4 * (STEPS + 1));
    // 오른쪽 아래 모서리부터 시계 방향 (화면 좌표: y 가 아래로)
    for quadrant in 0..4 {
        for k in 0..=STEPS {
            let t = (quadrant as f32 + k as f32 / STEPS as f32) * FRAC_PI_2;
            let (s, c) = t.sin_cos();
            let cx = if c >= 0.0 { w - r } else { r };
            let cy = if s >= 0.0 { h - r } else { r };
            let x = cx + c.signum() * c.abs().powf(2.0 / n) * r;
            let y = cy + s.signum() * s.abs().powf(2.0 / n) * r;
            points.push(format!("{x:.2} {y:.2}"));
        }
    }
    format!("M{}Z", points.join(" L"))
}

#[test]
fn closed_path_inside_box() {
    let d = superellipse_rect(100.0, 40.0, 20.0, 2.46);
    assert!(d.starts_with('M') && d.ends_with('Z'));
    for p in d.trim_matches(|c| c == 'M' || c == 'Z').split(" L") {
        let (x, y) = p.split_once(' ').unwrap();
        let (x, y): (f32, f32) = (x.parse().unwrap(), y.parse().unwrap());
        assert!((-0.01..=100.01).contains(&x) && (-0.01..=40.01).contains(&y));
    }
}
