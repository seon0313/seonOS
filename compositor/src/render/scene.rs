//! 바탕화면 요소(상단바, 독, 창)가 로그인할 때 나타나고 로그아웃할 때 사라지는 움직임. 배경은 움직이지 않는다.
//!
//! 모두 옅은 데서 짙어지면서, 상단바는 위에서, 독은 아래에서 미끄러져 들어오고, 창은 살짝 올라온다. 도중에 뒤집어도 그 자리에서 이어진다.

use std::time::{Duration, Instant};

use seon_anim::{preset, preset::ms, Animation, Curve, Preset};

use super::plate::Look;

/// 화면 밖으로 나가는 거리 (독은 그림자까지)
const BAR: f64 = -34.0;
const DOCK: f64 = 92.0;
const WINDOW: f64 = 8.0;

const WINDOW_IN: Preset = Preset { duration: ms(320), curve: Curve::Enter };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    pub bar: Look,
    pub dock: Look,
    /// 창과, 그 위에 뜨는 메뉴·제어센터·확인 창
    pub window: Look,
    pub moving: bool,
}

#[derive(Default)]
pub struct Scene([Option<Animation>; 3]);

impl Scene {
    /// `desktop` = 바탕화면이 보여야 하나. `pause` = 나타나기 전에 배경만 남아 있는 시간. `scale` = 화면 픽셀에 맞추기
    pub fn update(&mut self, desktop: bool, pause: Duration, animate: bool, scale: f64, now: Instant) -> Now {
        let to = if desktop { 1.0 } else { 0.0 };
        let mut moving = false;
        let mut go = |i: usize, enter: Preset, wait: Duration| {
            let still = Animation::starting_at(to, to, preset::MICRO, now);
            let anim = self.0[i].get_or_insert(still);
            if !animate {
                *anim = still;
            } else if anim.to != to {
                let (preset, wait) = if desktop { (enter, pause + wait) } else { (preset::CLOSE, Duration::ZERO) };
                *anim = Animation::starting_at(anim.value(now), to, preset, now + wait);
            }
            moving |= anim.from != anim.to && !anim.is_done(now);
            anim.value(now)
        };
        let (bar, dock, window) = (go(0, preset::EMPHASIZED, ms(0)), go(1, preset::EMPHASIZED, ms(40)), go(2, WINDOW_IN, ms(60)));
        let place = |t: f64, away: f64, alpha: f64| Look { alpha: alpha as f32, offset: ((away * (1.0 - t) * scale).round() / scale) as f32, moving: false };
        Now { bar: place(bar, BAR, bar), dock: place(dock, DOCK, dock), window: place(window, WINDOW, window), moving }
    }
}

#[test]
fn background_alone_in_between() {
    use crate::login::PAUSE;
    let (mut s, t0) = (Scene::default(), Instant::now());
    let at = |n| t0 + ms(n);
    let first = s.update(true, PAUSE, true, 1.0, t0);
    assert!(first.bar.offset == 0.0 && first.window.alpha == 1.0 && !first.moving);

    // 로그아웃: 다 사라진 뒤에는 아무것도 없다
    assert!(s.update(false, PAUSE, true, 1.0, t0).moving);
    let away = s.update(false, PAUSE, true, 1.0, at(170));
    assert!(away.bar.alpha == 0.0 && away.dock.alpha == 0.0 && away.window.alpha == 0.0 && !away.moving);

    // 로그인: 잠깐 배경만 있다가
    s.update(true, PAUSE, true, 1.0, at(1000));
    let pause = s.update(true, PAUSE, true, 1.0, at(1000) + PAUSE);
    assert!(pause.bar.alpha == 0.0 && pause.window.alpha == 0.0 && pause.moving);
    let done = s.update(true, PAUSE, true, 1.0, at(1000) + PAUSE + ms(420));
    assert_eq!(done, first);
    // 끄면 바로
    assert_eq!(s.update(false, PAUSE, false, 1.0, at(3000)).window.alpha, 0.0);
}
