//! 화면 전체를 덮는 것: 확인 창 뒤를 어둡게 하는 막과, 끝나는 화면 (잠자기, 재시동·종료, 로그아웃).
//!
//! 끝나는 화면은 창과 셸이 먼저 사라지고 → 검은 화면(로그아웃은 바탕화면 그대로) → 로고 순서로 넘어간다.
//! 되돌리면(깨어남, 종료 실패) 지금 모습에서 거꾸로 이어진다.

use std::time::{Duration, Instant};

use seon_anim::{preset, Animation, Curve, Preset};
use seon_ipc::Curtain;
use seon_theme::{Palette, Rgba};
use smithay::{
    backend::renderer::{
        element::{
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            solid::{SolidColorBuffer, SolidColorRenderElement},
            Kind,
        },
        gles::GlesRenderer,
        Color32F,
    },
    utils::{Logical, Rectangle, Scale, Size},
};

use crate::decorations;

/// 로고의 크기, 화면 한가운데보다 이만큼 위
const LOGO: i32 = 88;
const LIFT: f64 = 34.0;
/// 검은 화면 위 로고의 색 (어두운 모드의 글자색)
const ON_BLACK: Rgba = Rgba(0xe4, 0xe2, 0xea, 1.0);

const VEIL: Preset = Preset { duration: preset::OPEN.duration, curve: Curve::Standard };

/// 이번 프레임의 정도 (모두 0..1)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    /// 확인 창 뒤의 막
    pub scrim: f32,
    /// 창, 독, 상단바
    pub desk: f32,
    pub black: f32,
    pub logo: f32,
    pub moving: bool,
}

#[derive(Default)]
struct Tracks {
    scrim: Option<Animation>,
    desk: Option<Animation>,
    black: Option<Animation>,
    logo: Option<Animation>,
}

impl Tracks {
    fn update(&mut self, asking: bool, curtain: Curtain, animate: bool, now: Instant) -> Now {
        let open = curtain == Curtain::None;
        let none = Duration::ZERO;
        let mut moving = false;
        // (값, 켜짐, 켜질 때의 길이와 늦추기, 꺼질 때의 길이와 늦추기)
        let mut go = |anim: &mut Option<Animation>, on: bool, up: (Preset, Duration), down: (Preset, Duration)| {
            let to = if on { 1.0 } else { 0.0 };
            let still = |v| Animation::starting_at(v, v, preset::MICRO, now);
            let anim = anim.get_or_insert_with(|| still(to));
            if !animate {
                *anim = still(to);
                return to as f32;
            }
            if anim.to != to {
                let (preset, wait) = if on { up } else { down };
                *anim = Animation::starting_at(anim.value(now), to, preset, now + wait);
            }
            moving |= anim.from != anim.to && !anim.is_done(now);
            anim.value(now) as f32
        };
        Now {
            scrim: go(&mut self.scrim, asking, (VEIL, none), (preset::CLOSE, none)),
            desk: go(&mut self.desk, open, (preset::MOVE, preset::ms(160)), (preset::MOVE, none)),
            black: go(&mut self.black, matches!(curtain, Curtain::Sleep | Curtain::Off), (preset::SCENE, preset::ms(80)), (preset::SCENE, none)),
            logo: go(&mut self.logo, matches!(curtain, Curtain::Off | Curtain::LogOut), (preset::MOVE, preset::ms(300)), (preset::MOVE, none)),
            moving,
        }
    }
}

#[derive(Default)]
pub struct Stage {
    tracks: Tracks,
    scrim: SolidColorBuffer,
    black: SolidColorBuffer,
    /// (색, 한 변의 픽셀) 에 맞춰 그려 둔 로고
    logo: Option<((u8, u8, u8, i32), MemoryRenderBuffer)>,
}

impl Stage {
    pub fn update(&mut self, asking: bool, curtain: Curtain, animate: bool, now: Instant) -> Now {
        let now = self.tracks.update(asking, curtain, animate, now);
        // 다 되돌아온 뒤에는 들고 있지 않는다
        if now.logo == 0.0 && curtain == Curtain::None {
            self.logo = None;
        }
        now
    }

    /// 확인 창 뒤, 나머지 모두의 앞
    pub fn scrim(&mut self, now: &Now, palette: &Palette, size: Size<i32, Logical>, scale: Scale<f64>) -> Option<SolidColorRenderElement> {
        fill(&mut self.scrim, palette.scrim.faded(now.scrim), size, scale)
    }

    pub fn black(&mut self, now: &Now, size: Size<i32, Logical>, scale: Scale<f64>) -> Option<SolidColorRenderElement> {
        fill(&mut self.black, Rgba(0, 0, 0, now.black), size, scale)
    }

    pub fn logo(
        &mut self,
        renderer: &mut GlesRenderer,
        now: &Now,
        curtain: Curtain,
        palette: &Palette,
        size: Size<i32, Logical>,
        scale: Scale<f64>,
    ) -> Option<MemoryRenderBufferRenderElement<GlesRenderer>> {
        if now.logo <= 0.0 {
            return None;
        }
        let side = (LOGO as f64 * scale.x).round() as i32;
        let c = if curtain == Curtain::LogOut { palette.on_surface } else { ON_BLACK };
        // 되돌아가는 동안은 그려 둔 색 그대로
        let key = match &self.logo {
            Some((key, _)) if curtain == Curtain::None => *key,
            _ => (c.0, c.1, c.2, side),
        };
        if self.logo.as_ref().is_none_or(|(k, _)| *k != key) {
            let svg = seon_icons::ink(include_str!("../../../settings/assets/logo.svg"), (key.0, key.1, key.2));
            self.logo = Some((key, decorations::raster(&svg, side as u32, side as u32)?));
        }
        let x = ((size.w - LOGO) as f64 / 2.0 * scale.x).round();
        let y = (((size.h - LOGO) as f64 / 2.0 - LIFT) * scale.y).round();
        let buffer = &self.logo.as_ref()?.1;
        // 그림은 화면 픽셀 크기로 그려 두었다: 전체를 LOGO 크기에
        let all = Rectangle::from_size((key.3 as f64, key.3 as f64).into());
        MemoryRenderBufferRenderElement::from_buffer(renderer, (x, y), buffer, Some(now.logo), Some(all), Some((LOGO, LOGO).into()), Kind::Unspecified).ok()
    }
}

fn fill(buffer: &mut SolidColorBuffer, c: Rgba, size: Size<i32, Logical>, scale: Scale<f64>) -> Option<SolidColorRenderElement> {
    if c.3 <= 0.0 {
        return None;
    }
    let ch = |v: u8| v as f32 / 255.0 * c.3;
    buffer.update(size, Color32F::new(ch(c.0), ch(c.1), ch(c.2), c.3));
    Some(SolidColorRenderElement::from_buffer(buffer, (0, 0), scale, 1.0, Kind::Unspecified))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_and_comes_back() {
        let (mut t, t0) = (Tracks::default(), Instant::now());
        let at = |ms| t0 + Duration::from_millis(ms);
        let first = t.update(false, Curtain::None, true, t0);
        assert_eq!(first, Now { scrim: 0.0, desk: 1.0, black: 0.0, logo: 0.0, moving: false });

        assert!(t.update(false, Curtain::Off, true, t0).moving);
        let mid = t.update(false, Curtain::Off, true, at(200));
        assert!(mid.desk < 1.0 && mid.black > 0.0 && mid.logo == 0.0);
        assert_eq!(t.update(false, Curtain::Off, true, at(200) + preset::CURTAIN), Now { scrim: 0.0, desk: 0.0, black: 1.0, logo: 1.0, moving: false });

        // 도중에 되돌려도 그 자리에서
        let mut t = Tracks::default();
        t.update(false, Curtain::None, true, t0);
        t.update(false, Curtain::Sleep, true, t0);
        let mid = t.update(false, Curtain::Sleep, true, at(300));
        let back = t.update(false, Curtain::None, true, at(300));
        assert_eq!((mid.desk, mid.black), (back.desk, back.black));
        assert_eq!(t.update(false, Curtain::None, true, at(2000)), first);

        // 애니메이션을 끄면 바로
        let now = t.update(true, Curtain::LogOut, false, at(2000));
        assert_eq!(now, Now { scrim: 1.0, desk: 0.0, black: 0.0, logo: 1.0, moving: false });
    }
}
