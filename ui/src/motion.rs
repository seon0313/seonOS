//! 부품 애니메이션 도구. 전부 seon-anim 곡선을 따라가고, 목표가 도중에 바뀌면 지금 값에서 이어진다.
//!
//!   Tween  - 0 ↔ 1 (호버, 켜짐, 보임)
//!   Glide  - 자리나 크기가 바뀔 때: 옛 값에서 새 값까지의 차이가 0 으로 줄어든다
//!   Eased  - 숫자가 바뀔 때 그 사이를 지나간다
//!   색 모드 - `set_mode` 로 바꾸면 `palette` 가 두 모드 사이를 지나간다
//!   덩어리째 옅게 - `faded` 안에서 그린 것은 모두 그만큼 옅다
//!
//! 설정에서 애니메이션을 끄면 `set_enabled(false)` → 모든 부품이 즉시 바뀐다.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use iced::advanced::renderer::Style;
use seon_anim::{preset, Animation, Preset};
use seon_theme::{palette as modes, Mode, Palette};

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

/// 자리나 크기가 갑자기 바뀌었을 때 옛 자리에서 이어지게 하는 차이. 목표 자체가 움직여도 (안의 줄이 펴지는 등) 늦지 않는다
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide(Option<Animation>);

impl Glide {
    /// 지금 `shown` 에 보이던 것의 목표가 `target` 이 됐다
    pub fn from(&mut self, shown: f32, target: f32, preset: Preset, now: Instant) {
        let gap = (shown - target) as f64;
        self.0 = (enabled() && gap.abs() > 0.01).then(|| Animation::starting_at(gap, 0.0, preset, now));
    }

    /// 목표에 더할 값
    pub fn get(&self, now: Instant) -> f32 {
        self.0.filter(|_| enabled()).map_or(0.0, |a| a.value(now) as f32)
    }

    pub fn busy(&self, now: Instant) -> bool {
        enabled() && self.0.is_some_and(|a| !a.is_done(now))
    }
}

/// 숫자가 바뀌면 사이 값을 지나간다
#[derive(Clone, Copy, Debug)]
pub struct Eased(Animation);

impl Eased {
    pub fn new(value: f32) -> Self {
        Self(Animation::new(value as f64, value as f64, TOGGLE))
    }

    pub fn set(&mut self, value: f32, now: Instant) {
        if self.0.to != value as f64 {
            self.0.retarget(value as f64, now);
        }
    }

    pub fn get(&self, now: Instant) -> f32 {
        if enabled() { self.0.value(now) as f32 } else { self.0.to as f32 }
    }

    pub fn busy(&self, now: Instant) -> bool {
        enabled() && !self.0.is_done(now)
    }
}

thread_local! {
    /// 0 = 어두움, 1 = 밝음
    static MODE: Cell<Option<Tween>> = const { Cell::new(None) };
    static OPACITY: Cell<f32> = const { Cell::new(1.0) };
}

/// 색 모드를 바꾼다. 처음 한 번은 바로, 그다음부터는 부드럽게. `seon_ui::theme` 이 부르므로 보통은 직접 부르지 않는다
pub fn set_mode(mode: Mode) {
    let light = mode == Mode::Light;
    let mut tween = MODE.get().unwrap_or_else(|| Tween::new(light, preset::SCENE));
    tween.set(light, Instant::now());
    MODE.set(Some(tween));
}

/// 색 모드가 넘어가는 중 (모든 부품이 다시 그려야 함)
pub fn mode_busy(now: Instant) -> bool {
    MODE.get().is_some_and(|t| t.busy(now))
}

/// 지금 얼마나 밝은 모드인가 (0 = 어두움, 1 = 밝음). 팔레트에 없는 색을 두 모드 사이로 섞을 때
pub fn lightness() -> f32 {
    MODE.get().map_or(0.0, |t| t.get(Instant::now()))
}

/// 지금 칠할 색들. `dark` = 모드를 아직 모를 때 쓸 것
pub(crate) fn palette(dark: bool) -> Palette {
    let light = MODE.get().map_or(if dark { 0.0 } else { 1.0 }, |t| t.get(Instant::now()));
    let p = match light {
        0.0 => modes::DARK,
        1.0 => modes::LIGHT,
        t => Palette::mix(&modes::DARK, &modes::LIGHT, t),
    };
    let k = opacity();
    if k < 1.0 { p.faded(k) } else { p }
}

/// 지금 그리는 덩어리의 투명도
pub fn opacity() -> f32 {
    OPACITY.get()
}

/// `draw` 안에서 그리는 것을 모두 k 만큼 옅게. 글자색을 물려주는 `Style` 도 옅어진 것으로 넘긴다
pub fn faded(k: f32, style: &Style, draw: impl FnOnce(&Style)) {
    let before = OPACITY.get();
    OPACITY.set(before * k);
    draw(&Style { text_color: crate::alpha(style.text_color, k) });
    OPACITY.set(before);
}

/// 글자를 갈아 끼울 때의 투명도: 앞의 것이 거의 사라진 뒤에 새것이 떠올라서 겹쳐 읽히지 않는다
pub fn through(t: f32) -> f32 {
    (t * 1.8 - 0.8).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn glide_starts_where_it_was() {
        let (mut g, now) = (Glide::default(), Instant::now());
        g.from(100.0, 40.0, TOGGLE, now);
        assert_eq!(40.0 + g.get(now), 100.0);
        let mid = now + Duration::from_millis(100);
        let shown = 40.0 + g.get(mid);
        // 도중에 목표가 또 바뀌어도 그 자리에서
        g.from(shown, 200.0, TOGGLE, mid);
        assert!((200.0 + g.get(mid) - shown).abs() < 0.01);
        assert_eq!(g.get(mid + Duration::from_secs(1)), 0.0);
    }

    #[test]
    fn mode_passes_between_palettes() {
        set_mode(Mode::Dark);
        assert_eq!(palette(false), modes::DARK);
        set_mode(Mode::Light);
        assert!(mode_busy(Instant::now()));
        let mid = Palette::mix(&modes::DARK, &modes::LIGHT, 0.5);
        assert!(mid.on_surface.0 > modes::LIGHT.on_surface.0 && mid.on_surface.0 < modes::DARK.on_surface.0);
        // 옅게 그리는 덩어리
        faded(0.5, &Style { text_color: iced::Color::WHITE }, |s| {
            assert_eq!(s.text_color.a, 0.5);
            assert!(palette(true).on_surface.3 < 0.51);
        });
        assert_eq!(opacity(), 1.0);
    }
}
