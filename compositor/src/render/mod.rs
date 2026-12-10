//! 화면 그리기. 백엔드(winit, 나중에 udev)는 프레임마다 `render` 만 호출하면 된다.
//!
//! 그리는 순서 (앞 → 뒤): Overlay 레이어 → Top 레이어(+블러) → 창(+타이틀바, 둥근 모서리, 그림자) → Bottom → Background → 바탕화면
//!
//!   blur.rs      - 반투명 바 뒤 블러
//!   wallpaper.rs - 바탕화면 그라데이션
//!   shadow.rs    - 창 그림자 + 테두리
//!   rounded.rs   - 창 본문 둥근 모서리
//!
//! 메뉴(seon-menu) 레이어는 나타날 때 seon-anim 으로 페이드 + 살짝 내려온다 (`appear`).

mod blur;
mod rounded;
mod shadow;
mod wallpaper;

use smithay::{
    backend::renderer::{
        damage::OutputDamageTracker,
        element::{memory::MemoryRenderBufferRenderElement, surface::WaylandSurfaceRenderElement, AsRenderElements},
        element::{Element, Id},
        gles::{
            element::{PixelShaderElement, TextureShaderElement},
            GlesPixelProgram, GlesRenderer, GlesTarget, GlesTexProgram,
        },
    },
    desktop::{layer_map_for_output, LayerSurface},
    output::Output,
    render_elements,
    utils::{Physical, Point, Rectangle, Scale},
    wayland::shell::wlr_layer::Layer,
};

use blur::Blur;
use rounded::Rounded;
use wallpaper::Wallpaper;

use crate::{decorations, Seon};

/// 바탕화면 셰이더 뒤 (보일 일 없음)
pub const BG_COLOR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

render_elements! {
    pub Elem<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Rounded=Rounded,
    Blur=TextureShaderElement,
    Shader=PixelShaderElement,
    Titlebar=MemoryRenderBufferRenderElement<GlesRenderer>,
}

/// 셰이더와 캐시 (백엔드가 하나 만들어 두고 매 프레임 넘긴다)
pub struct Effects {
    blur: Blur,
    scene: Scene,
}

/// 블러 재료(아래 장면)를 그릴 때도 쓰는 것들
struct Scene {
    wallpaper: Option<PixelShaderElement>,
    wallpapers: Wallpaper,
    shadow: GlesPixelProgram,
    rounded: GlesTexProgram,
}

impl Effects {
    pub fn new(renderer: &mut GlesRenderer) -> Self {
        let scene = Scene { wallpaper: None, wallpapers: Wallpaper::new(renderer), shadow: shadow::program(renderer), rounded: rounded::program(renderer) };
        Self { blur: Blur::new(renderer), scene }
    }
}

pub fn render(
    renderer: &mut GlesRenderer,
    fb: &mut GlesTarget<'_>,
    damage: &mut OutputDamageTracker,
    fx: &mut Effects,
    state: &Seon,
    output: &Output,
) {
    let scale = Scale::from(output.current_scale().fractional_scale());
    let top = layers(output, &[Layer::Overlay, Layer::Top]);
    let area = Rectangle::from_size(output_size(output));
    fx.scene.wallpaper = Some(fx.scene.wallpapers.element(state.settings.mode, area));

    // 블러가 필요한 레이어가 있으면, 그 아래 장면을 흐린 텍스처로 준비
    let blur_on = state.settings.blur && top.iter().any(|l| blur::target(l).is_some());
    let (blur, scene) = (&mut fx.blur, &fx.scene);
    if blur_on {
        blur.capture(renderer, output, |r, s| below(r, scene, state, output, s));
    }

    let mut elems: Vec<Elem> = vec![];
    for layer in &top {
        let a = appear(state, layer);
        elems.extend(layer_elems(renderer, output, layer, scale, a).into_iter().map(Elem::from));
        if blur_on {
            elems.extend(blur.patch(renderer, output, layer, a).map(Elem::from));
        }
        elems.extend(float_shadow(scene, state, output, layer).map(Elem::from));
    }
    elems.extend(below(renderer, scene, state, output, scale));

    if let Err(e) = damage.render_output(renderer, fb, 0, &elems, BG_COLOR) {
        tracing::warn!("render failed: {e:?}");
    }
}

/// 창(+타이틀바) + Bottom/Background 레이어 + 바탕화면 (블러의 재료이기도 함)
fn below(renderer: &mut GlesRenderer, scene: &Scene, state: &Seon, output: &Output, scale: Scale<f64>) -> Vec<Elem> {
    let mut elems: Vec<Elem> = vec![];
    // 앞(위) 창부터
    for window in state.space.elements().rev() {
        let Some(geo) = state.space.element_geometry(window) else { continue };
        let loc = (geo.loc - window.geometry().loc).to_physical_precise_round(scale);
        let surfaces = window.render_elements::<WaylandSurfaceRenderElement<_>>(renderer, loc, scale, 1.0);
        // 스스로 그리는 창(CSD)은 모서리·그림자도 앱이 그린다
        if !decorations::is_decorated(window) {
            elems.extend(surfaces.into_iter().map(Elem::from));
            continue;
        }
        let title = decorations::TITLE_H;
        let frame = Rectangle::new(geo.loc - Point::from((0, title)), (geo.size.w, geo.size.h + title).into());
        let main = Id::from_wayland_resource(window.toplevel().unwrap().wl_surface());
        for s in surfaces {
            // 본문 표면만 둥글게 (팝업 등은 그대로)
            elems.push(if *s.id() == main {
                let radius = (seon_theme::window::RADIUS * scale.x) as f32;
                Rounded { inner: s, program: scene.rounded.clone(), frame: frame.to_physical_precise_round(scale), radius }.into()
            } else {
                s.into()
            });
        }
        elems.extend(decorations::titlebar(renderer, state, window, geo, scale).map(Elem::from));
        let style = shadow::Style::window(state.settings.palette());
        elems.push(shadow::element(&scene.shadow, window.user_data(), frame, style).into());
    }
    for layer in layers(output, &[Layer::Bottom, Layer::Background]) {
        elems.extend(layer_elems(renderer, output, &layer, scale, 1.0).into_iter().map(Elem::from));
    }
    elems.extend(scene.wallpaper.clone().map(Elem::from));
    elems
}

/// 떠 있는 레이어(독) 아래 그림자
fn float_shadow(scene: &Scene, state: &Seon, output: &Output, layer: &LayerSurface) -> Option<PixelShaderElement> {
    let radius = match layer.namespace() {
        "seon-dock" => seon_theme::dock::RADIUS,
        "seon-menu" => seon_theme::radius::MD,
        _ => return None,
    };
    let mut geo = layer_map_for_output(output).layer_geometry(layer)?;
    // 나타나는 중이면 그림자도 같이 (layer_elems 와 같은 움직임)
    let a = appear(state, layer);
    geo.loc.y -= ((1.0 - a) as f64 * SLIDE).round() as i32;
    let style = shadow::Style { opacity: a, ..shadow::Style::float(state.settings.palette(), radius) };
    Some(shadow::element(&scene.shadow, layer.user_data(), geo, style))
}

/// 출력의 논리 크기
fn output_size(output: &Output) -> smithay::utils::Size<i32, smithay::utils::Logical> {
    let mode = output.current_mode().map_or((1, 1).into(), |m| m.size);
    mode.to_f64().to_logical(output.current_scale().fractional_scale()).to_i32_round()
}

fn layers(output: &Output, kinds: &[Layer]) -> Vec<LayerSurface> {
    let map = layer_map_for_output(output);
    kinds.iter().flat_map(|k| map.layers_on(*k).rev().cloned().collect::<Vec<_>>()).collect()
}

/// alpha < 1 이면 나타나는 중: 투명도와 함께 살짝 위에서 내려온다
fn layer_elems(renderer: &mut GlesRenderer, output: &Output, layer: &LayerSurface, scale: Scale<f64>, alpha: f32) -> Vec<WaylandSurfaceRenderElement<GlesRenderer>> {
    let Some(geo) = layer_map_for_output(output).layer_geometry(layer) else { return vec![] };
    let mut loc: Point<i32, Physical> = geo.loc.to_physical_precise_round(scale);
    loc.y -= ((1.0 - alpha) as f64 * SLIDE * scale.y).round() as i32;
    layer.render_elements(renderer, loc, scale, alpha)
}

/// 나타날 때 애니메이션하는 레이어 (메뉴)
const APPEAR: &[&str] = &["seon-menu"];
const SLIDE: f64 = 6.0;

/// 레이어가 나타난 정도 0 → 1 (seon-anim OPEN). 처음 그려진 시각을 레이어에 기억해 둔다
fn appear(state: &Seon, layer: &LayerSurface) -> f32 {
    if !state.settings.animations || !APPEAR.contains(&layer.namespace()) {
        return 1.0;
    }
    let now = std::time::Instant::now();
    layer.user_data().insert_if_missing(|| now);
    let start = *layer.user_data().get::<std::time::Instant>().unwrap();
    seon_anim::Animation::starting_at(0.0, 1.0, seon_anim::preset::OPEN, start).value(now) as f32
}
