//! 색 모드와 블러가 바뀌는 동안의 사이 모습. 배경 그림(wallpaper.rs), 셸의 부품(seon-ui)과 같은 길이로 넘어간다.

use std::time::Instant;

use seon_anim::{preset, Animation, Preset};
use seon_config::{Mode, Settings};
use seon_theme::{palette, Palette};

#[derive(Default)]
pub struct Tone {
    light: Option<Animation>,
    blur: Option<Animation>,
}

/// 이번 프레임에 쓸 것
pub struct Now {
    pub palette: Palette,
    /// 판 뒤 블러의 진하기 0~1
    pub blur: f32,
    pub moving: bool,
}

impl Tone {
    pub fn update(&mut self, settings: &Settings, now: Instant) -> Now {
        let light = follow(&mut self.light, settings.mode == Mode::Light, preset::SCENE, settings.animations, now);
        let blur = follow(&mut self.blur, settings.blur, preset::MOVE, settings.animations, now);
        let palette = match light.0 {
            0.0 => palette::DARK,
            1.0 => palette::LIGHT,
            t => Palette::mix(&palette::DARK, &palette::LIGHT, t),
        };
        Now { palette, blur: blur.0, moving: light.1 || blur.1 }
    }
}

/// on 을 따라가는 0~1 값과 아직 움직이는 중인지. 처음에는 바로
fn follow(anim: &mut Option<Animation>, on: bool, preset: Preset, animate: bool, now: Instant) -> (f32, bool) {
    let to = if on { 1.0 } else { 0.0 };
    let anim = anim.get_or_insert_with(|| Animation::starting_at(to, to, preset, now));
    if !animate {
        *anim = Animation::starting_at(to, to, preset, now);
        return (to as f32, false);
    }
    if anim.to != to {
        anim.retarget(to, now);
    }
    (anim.value(now) as f32, anim.from != anim.to && !anim.is_done(now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn passes_between_and_rests() {
        let (mut tone, t0) = (Tone::default(), Instant::now());
        let mut s = Settings { mode: Mode::Dark, blur: true, animations: true, ..Default::default() };
        let first = tone.update(&s, t0);
        assert!(first.palette == palette::DARK && first.blur == 1.0 && !first.moving);

        (s.mode, s.blur) = (Mode::Light, false);
        assert!(tone.update(&s, t0).moving);
        let mid = tone.update(&s, t0 + Duration::from_millis(130));
        assert!(mid.moving && mid.blur > 0.0 && mid.blur < 1.0);
        // 도중에 되돌려도 그 자리에서
        s.blur = true;
        assert!((tone.update(&s, t0 + Duration::from_millis(130)).blur - mid.blur).abs() < 1e-3);
        let end = tone.update(&s, t0 + Duration::from_secs(1));
        assert!(end.palette == palette::LIGHT && end.blur == 1.0 && !end.moving);

        // 애니메이션을 끄면 바로
        (s.mode, s.animations) = (Mode::Dark, false);
        let now = tone.update(&s, t0 + Duration::from_secs(1));
        assert!(now.palette == palette::DARK && !now.moving);
    }
}
