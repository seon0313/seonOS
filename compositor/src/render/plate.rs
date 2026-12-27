//! 셸 레이어의 반투명 판: 어디에, 어떤 모양으로 블러와 그림자를 깔지, 지금 얼마나 보이는지.
//!
//! - 독·제어센터처럼 표면보다 판이 작은 레이어는 앱이 IPC 로 모양을 알려준다 (seon-ipc `Shape`)
//! - 나머지(상단바, 앱 메뉴)는 표면 전체가 판 하나 (`whole`)
//! - 메뉴와 제어센터는 나타날 때 페이드하며 살짝 내려오고(확인 창은 올라오고), 숨길 때 거꾸로 (`Fade`). 도중에 뒤집어도 이어진다

use std::cell::RefCell;
use std::time::Instant;

use seon_anim::{preset, Animation};
use seon_ipc::{Rect, Shade};
use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    desktop::{layer_map_for_output, LayerSurface},
    output::Output,
    utils::{Logical, Rectangle},
};

use crate::Seon;

/// 화면 위 판 하나 (논리 좌표)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub rect: Rect,
    pub radius: f32,
    pub shade: Option<Shade>,
    pub lift: f32,
    pub alpha: f32,
}

impl Plate {
    /// 판을 덮는 정수 사각형 (사방으로 margin 만큼 넓게)
    pub fn bounds(&self, margin: f32) -> Rectangle<i32, Logical> {
        let r = self.rect;
        let (x0, y0) = ((r.x - margin).floor() as i32, (r.y - margin).floor() as i32);
        let (x1, y1) = ((r.x + r.w + margin).ceil() as i32, (r.y + r.h + margin).ceil() as i32);
        Rectangle::new((x0, y0).into(), ((x1 - x0).max(1), (y1 - y0).max(1)).into())
    }
}

/// 표면 전체가 판인 레이어: (이름, 모서리, 그림자)
fn whole(namespace: &str) -> Option<(f32, Option<Shade>)> {
    match namespace {
        "seon-panel" => Some((0.0, None)),
        "seon-menu" => Some((seon_theme::radius::MD, Some(Shade::Float))),
        _ => None,
    }
}

/// 이 레이어의 판들. `look` = 지금 보이는 정도
pub fn plates(state: &Seon, output: &Output, layer: &LayerSurface, look: Look) -> Vec<Plate> {
    let Some(geo) = layer_map_for_output(output).layer_geometry(layer) else { return vec![] };
    if look.alpha <= 0.0 || !has_content(layer) {
        return vec![];
    }
    let (x, y) = (geo.loc.x as f32, geo.loc.y as f32 + look.offset);
    if let Some(shape) = state.shapes.get(layer.namespace()) {
        let at = |p: &seon_ipc::Plate| Plate {
            rect: Rect { x: p.rect.x + x, y: p.rect.y + y, ..p.rect },
            radius: p.radius,
            shade: Some(p.shade),
            lift: p.lift,
            alpha: look.alpha * p.alpha,
        };
        return shape.plates.iter().map(at).filter(|p| p.alpha > 0.0).collect();
    }
    let rect = Rect::new(x, y, geo.size.w as f32, geo.size.h as f32);
    whole(layer.namespace()).map(|(radius, shade)| Plate { rect, radius, shade, lift: 0.0, alpha: look.alpha }).into_iter().collect()
}

/// 지금 보이는 정도: 투명도, 세로로 밀린 정도(논리 픽셀), 아직 움직이는 중인지
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub alpha: f32,
    pub offset: f32,
    pub moving: bool,
}

/// 나타나고 사라질 때 애니메이션하는 레이어
const FADES: &[&str] = &["seon-menu", "seon-control", crate::wm::ASK];
/// 나타날 때 이만큼 위에서 내려온다
const SLIDE: f32 = 6.0;
/// 확인 창은 이만큼 아래에서 올라온다
const RISE: f32 = 10.0;

#[derive(Default)]
pub struct Fade {
    anim: Option<Animation>,
    pub hidden: bool,
}

type Cell = RefCell<Fade>;

pub fn fade(layer: &LayerSurface) -> &Cell {
    layer.user_data().insert_if_missing(Cell::default);
    layer.user_data().get::<Cell>().unwrap()
}

/// 레이어가 지금 얼마나 보이나. 앱이 첫 그림을 낸 순간부터 나타나기 시작한다
pub fn look(state: &Seon, layer: &LayerSurface, now: Instant) -> Look {
    if !FADES.contains(&layer.namespace()) {
        return Look { alpha: 1.0, offset: 0.0, moving: false };
    }
    let mut fade = fade(layer).borrow_mut();
    let target = if fade.hidden { 0.0 } else { 1.0 };
    if fade.anim.is_none() && !has_content(layer) {
        return Look { alpha: 0.0, offset: 0.0, moving: false };
    }
    let anim = fade.anim.get_or_insert_with(|| Animation::starting_at(0.0, target, preset::OPEN, now));
    if anim.to != target {
        // 지금 값에서 이어서 (열리는 중에 닫거나, 닫히는 중에 다시 열어도 튀지 않게)
        let preset = if target > 0.0 { preset::OPEN } else { preset::CLOSE };
        *anim = Animation::starting_at(anim.value(now), target, preset, now);
    }
    if !state.settings.animations {
        return Look { alpha: target as f32, offset: 0.0, moving: false };
    }
    let alpha = anim.value(now) as f32;
    // 판과 표면이 어긋나지 않게 화면 픽셀에 맞춘다
    let scale = state.scale() as f32;
    let from = if layer.namespace() == crate::wm::ASK { RISE } else { -SLIDE };
    let offset = (from * (1.0 - alpha) * scale).round() / scale;
    Look { alpha, offset, moving: !anim.is_done(now) }
}

/// 앱이 그림을 냈나 (레이어가 생기고 첫 프레임이 오기 전엔 false)
pub fn has_content(layer: &LayerSurface) -> bool {
    with_renderer_surface_state(layer.wl_surface(), |s| s.buffer().is_some()).unwrap_or(false)
}
