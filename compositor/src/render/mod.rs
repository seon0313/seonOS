//! 화면 그리기. 백엔드(winit, 나중에 udev)는 프레임마다 `render` 만 호출하면 된다.
//!
//! 그리는 순서 (앞 → 뒤): Overlay 레이어 → Top 레이어(+블러) → 창(+타이틀바) → Bottom → Background

mod blur;

use smithay::{
    backend::renderer::{
        damage::OutputDamageTracker,
        element::{memory::MemoryRenderBufferRenderElement, surface::WaylandSurfaceRenderElement, AsRenderElements},
        gles::{element::TextureShaderElement, GlesRenderer, GlesTarget},
    },
    desktop::{layer_map_for_output, LayerSurface},
    output::Output,
    render_elements,
    utils::{Physical, Point, Scale},
    wayland::shell::wlr_layer::Layer,
};

pub use blur::Blur;

use crate::{decorations, Seon};

/// 바탕화면 색 (seon-theme). TODO: 배경화면은 Background 레이어 클라이언트로
pub const BG_COLOR: [f32; 4] = {
    let c = seon_theme::color::DESKTOP;
    [c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0, 1.0]
};

render_elements! {
    pub Elem<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Blur=TextureShaderElement,
    Titlebar=MemoryRenderBufferRenderElement<GlesRenderer>,
}

pub fn render(
    renderer: &mut GlesRenderer,
    fb: &mut GlesTarget<'_>,
    damage: &mut OutputDamageTracker,
    blur: &mut Blur,
    state: &Seon,
    output: &Output,
) {
    let scale = Scale::from(output.current_scale().fractional_scale());
    let top = layers(output, &[Layer::Overlay, Layer::Top]);

    // 블러가 필요한 레이어가 있으면, 그 아래 장면을 흐린 텍스처로 준비
    let blur_on = state.settings.blur && top.iter().any(|l| blur::target(l).is_some());
    if blur_on {
        blur.capture(renderer, output, |r, s| below(r, state, output, s));
    }

    let mut elems: Vec<Elem> = vec![];
    for layer in &top {
        elems.extend(layer_elems(renderer, output, layer, scale).into_iter().map(Elem::from));
        if blur_on {
            elems.extend(blur.patch(renderer, output, layer).map(Elem::from));
        }
    }
    elems.extend(below(renderer, state, output, scale));

    if let Err(e) = damage.render_output(renderer, fb, 0, &elems, BG_COLOR) {
        tracing::warn!("render failed: {e:?}");
    }
}

/// 창(+타이틀바) + Bottom/Background 레이어 (블러의 재료이기도 함)
fn below(renderer: &mut GlesRenderer, state: &Seon, output: &Output, scale: Scale<f64>) -> Vec<Elem> {
    let mut elems: Vec<Elem> = vec![];
    // 앞(위) 창부터
    for window in state.space.elements().rev() {
        let Some(geo) = state.space.element_geometry(window) else { continue };
        let loc = (geo.loc - window.geometry().loc).to_physical_precise_round(scale);
        elems.extend(window.render_elements::<WaylandSurfaceRenderElement<_>>(renderer, loc, scale, 1.0).into_iter().map(Elem::from));
        if decorations::is_decorated(window) {
            elems.extend(decorations::titlebar(renderer, state, window, geo, scale).map(Elem::from));
        }
    }
    for layer in layers(output, &[Layer::Bottom, Layer::Background]) {
        elems.extend(layer_elems(renderer, output, &layer, scale).into_iter().map(Elem::from));
    }
    elems
}

fn layers(output: &Output, kinds: &[Layer]) -> Vec<LayerSurface> {
    let map = layer_map_for_output(output);
    kinds.iter().flat_map(|k| map.layers_on(*k).rev().cloned().collect::<Vec<_>>()).collect()
}

fn layer_elems(renderer: &mut GlesRenderer, output: &Output, layer: &LayerSurface, scale: Scale<f64>) -> Vec<WaylandSurfaceRenderElement<GlesRenderer>> {
    let Some(geo) = layer_map_for_output(output).layer_geometry(layer) else { return vec![] };
    let loc: Point<i32, Physical> = geo.loc.to_physical_precise_round(scale);
    layer.render_elements(renderer, loc, scale, 1.0)
}
