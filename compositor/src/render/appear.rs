//! 새 창이 떠오르는 움직임: 살짝 아래에서 올라오며 나타난다.

use std::cell::Cell;
use std::time::Instant;

use seon_anim::{preset, Animation};
use smithay::{backend::renderer::utils::with_renderer_surface_state, desktop::Window};

use super::plate::Look;
use crate::Seon;

/// 이만큼 아래에서 올라온다
const RISE: f64 = 10.0;

/// 첫 그림이 나온 때
#[derive(Default)]
struct Shown(Cell<Option<Instant>>);

pub fn look(state: &Seon, window: &Window, now: Instant) -> Look {
    let still = Look { alpha: 1.0, offset: 0.0, moving: false };
    window.user_data().insert_if_missing(Shown::default);
    let shown = &window.user_data().get::<Shown>().unwrap().0;
    let Some(start) = shown.get() else {
        let ready = window.toplevel().is_some_and(|t| with_renderer_surface_state(t.wl_surface(), |s| s.buffer().is_some()).unwrap_or(false));
        if ready {
            shown.set(Some(now));
        }
        return if state.settings.animations { Look { alpha: 0.0, moving: ready, ..still } } else { still };
    };
    let anim = Animation::starting_at(0.0, 1.0, preset::OPEN, start);
    if !state.settings.animations || anim.is_done(now) {
        return still;
    }
    let (t, scale) = (anim.value(now), state.scale());
    Look { alpha: t as f32, offset: ((RISE * (1.0 - t) * scale).round() / scale) as f32, moving: true }
}
