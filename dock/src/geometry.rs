//! 독의 치수 계산 (화면과 상관없는 순수 계산).
//!
//! 쉬는 모습: 여백 8 · 아이콘 48 · 간격 8, 마지막 앱 앞에 구분선.
//! 커서가 올라가면 가까운 아이콘일수록 커지고(최대 1.45배, 140px 까지), 커서 아래 지점은 제자리에 있다.
//! 좌표 x 는 쉬는 판의 왼쪽 끝이 0.

use std::sync::OnceLock;

use seon_apps::{pinned::SETUP, App, APPS};
use seon_theme::dock::{GAP, ICON, MAGNIFY, PADDING, REACH, SEPARATOR};

/// 자리의 수. 설치 앱을 시험할 때만 마지막까지 쓴다
pub const N: usize = APPS.len() + 1;

/// 독에 놓이는 앱들
pub fn apps() -> &'static [&'static App] {
    static LIST: OnceLock<Vec<&App>> = OnceLock::new();
    LIST.get_or_init(|| APPS.iter().chain(seon_ipc::in_setup().then_some(&SETUP)).collect())
}

/// 움직이는 값 전부. 이 값들을 섞으면(lerp) 중간 모습이 된다
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// 판 왼쪽 끝
    pub left: f32,
    pub sizes: [f32; N],
}

/// 아이콘 앞에 놓이는 것들의 폭
fn before(i: usize) -> f32 {
    match i {
        0 => PADDING,
        i if apps()[i].separated => GAP + SEPARATOR + GAP,
        _ => GAP,
    }
}

impl Frame {
    pub const REST: Frame = Frame { left: 0.0, sizes: [ICON; N] };

    /// 커서가 u 에 있을 때
    pub fn at(u: f32) -> Self {
        let rest = Self::REST;
        let u = u.clamp(0.0, rest.width());
        let sizes = std::array::from_fn(|i| {
            if i >= apps().len() {
                return ICON;
            }
            let d = (u - rest.icon(i).0 - ICON / 2.0).abs();
            let near = if d < REACH { (1.0 + (std::f32::consts::PI * d / REACH).cos()) / 2.0 } else { 0.0 };
            ICON * (1.0 + MAGNIFY * near)
        });
        let grown = Frame { left: 0.0, sizes };
        // 커서 아래 지점이 커진 뒤 어디로 가는지 → 그만큼 되돌려 제자리에
        let (mut from, mut to, mut moved) = (0.0, 0.0, 0.0);
        for (w, big) in rest.segments().zip(grown.segments()) {
            if u >= from && u <= from + w {
                moved = to + (u - from) / w * big;
            }
            from += w;
            to += big;
        }
        Frame { left: u - moved, sizes }
    }

    /// 왼쪽부터 차례로: 빈칸, 아이콘, 빈칸, 아이콘 … 빈칸
    fn segments(&self) -> impl Iterator<Item = f32> + '_ {
        (0..apps().len()).flat_map(|i| [before(i), self.sizes[i]]).chain([PADDING])
    }

    pub fn width(&self) -> f32 {
        self.segments().sum()
    }

    /// (왼쪽 x, 크기)
    pub fn icon(&self, i: usize) -> (f32, f32) {
        let x = self.left + self.segments().take(2 * i + 1).sum::<f32>();
        (x, self.sizes[i])
    }

    pub fn separators(&self) -> impl Iterator<Item = f32> + '_ {
        (0..apps().len()).filter(|&i| apps()[i].separated).map(|i| self.icon(i).0 - GAP - SEPARATOR)
    }

    pub fn lerp(self, to: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Frame { left: l(self.left, to.left), sizes: std::array::from_fn(|i| l(self.sizes[i], to.sizes[i])) }
    }
}

/// 커서에서 가장 가까운 앱 (이름표)
pub fn nearest(u: f32) -> usize {
    let distance = |i: usize| (Frame::REST.icon(i).0 + ICON / 2.0 - u).abs();
    (0..apps().len()).min_by(|&a, &b| distance(a).total_cmp(&distance(b))).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_matches_the_sheet() {
        assert_eq!(Frame::REST.width(), 410.0);
        assert_eq!(Frame::REST.icon(0), (8.0, 48.0));
        assert_eq!(Frame::REST.icon(6), (354.0, 48.0));
        assert_eq!(Frame::REST.separators().collect::<Vec<_>>(), vec![344.0]);
    }

    #[test]
    fn point_under_the_cursor_stays() {
        // 아이콘 3 의 가운데: 커져도 가운데가 그 자리
        let u = Frame::REST.icon(3).0 + 24.0;
        let (x, size) = Frame::at(u).icon(3);
        assert!((size - 48.0 * 1.45).abs() < 1e-3);
        assert!((x + size / 2.0 - u).abs() < 1e-3);
        assert_eq!(nearest(u), 3);
    }

    #[test]
    fn moves_smoothly() {
        // 커서가 1px 움직일 때 어디도 크게 튀지 않는다 (판 끝 포함)
        let mut last = Frame::at(0.0);
        for u in 1..=410 {
            let f = Frame::at(u as f32);
            assert!((f.left - last.left).abs() < 2.5, "{u}: {} → {}", last.left, f.left);
            assert!((0..apps().len()).all(|i| (f.icon(i).0 - last.icon(i).0).abs() < 2.5));
            last = f;
        }
    }
}
