//! 화면 그리기. 백엔드(winit, 나중에 udev)는 프레임마다 `render` 만 호출하면 된다.
//!
//! 그리는 순서 (앞 → 뒤): 마우스 포인터 → 끝나는 화면 → 확인 창 → 어두운 막 → Overlay 레이어 → Top 레이어(+판 블러·그림자) → 창(+타이틀바, 둥근 모서리, 그림자) → Bottom → Background → 바탕화면
//!
//!   plate.rs     - 셸 레이어의 반투명 판 모양, 메뉴·제어센터가 나타나고 사라지는 정도
//!   blur.rs      - 판 뒤 블러
//!   wallpaper.rs - 바탕화면 그림과 겹쳐 바꾸기
//!   tone.rs      - 색 모드와 블러가 바뀌는 동안의 사이 모습
//!   shadow.rs    - 창·판 그림자 + 창 테두리
//!   pointer.rs   - 마우스 포인터
//!   rounded.rs   - 창 본문 둥근 모서리
//!   appear.rs    - 새 창이 떠오르는 움직임
//!   curtain.rs   - 확인 창 뒤의 어두운 막, 끝나는 화면
//!   scene.rs     - 로그인·로그아웃할 때 상단바, 독, 창이 나타나고 사라지는 움직임
//!
//! `render` 는 아직 움직이는 것(`Moving`)을 돌려준다 → 백엔드가 다음 프레임도 그린다. 없으면 무언가 바뀔 때까지 쉰다.

mod appear;
mod blur;
mod curtain;
pub mod plate;
mod pointer;
mod rounded;
mod scene;
mod shadow;
mod tone;
mod wallpaper;

use std::time::Instant;

use seon_ipc::{Curtain, Shade};
use smithay::{
    backend::renderer::{
        damage::OutputDamageTracker,
        element::{memory::MemoryRenderBufferRenderElement, solid::SolidColorRenderElement, surface::WaylandSurfaceRenderElement, texture::TextureRenderElement, AsRenderElements},
        element::{Element, Id},
        gles::{
            element::{PixelShaderElement, TextureShaderElement},
            GlesPixelProgram, GlesRenderer, GlesTarget, GlesTexProgram, GlesTexture,
        },
        sync::SyncPoint,
        Color32F,
    },
    desktop::{layer_map_for_output, LayerSurface},
    output::Output,
    render_elements,
    utils::{Physical, Point, Rectangle, Scale},
    wayland::shell::wlr_layer::Layer,
};

use blur::Blur;
use pointer::Pointer;
use rounded::Rounded;
use seon_theme::{Palette, Shadow};
use tone::Tone;
use wallpaper::Wallpaper;

use crate::{decorations, Seon};

render_elements! {
    pub Elem<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Rounded=Rounded,
    Blur=TextureShaderElement,
    Shader=PixelShaderElement,
    Titlebar=MemoryRenderBufferRenderElement<GlesRenderer>,
    Wallpaper=TextureRenderElement<GlesTexture>,
    Solid=SolidColorRenderElement,
}

/// 셰이더와 캐시 (백엔드가 하나 만들어 두고 매 프레임 넘긴다)
pub struct Effects {
    blur: Blur,
    wallpaper: Wallpaper,
    tone: Tone,
    pointer: Pointer,
    stage: curtain::Stage,
    scene: scene::Scene,
    programs: Programs,
}

struct Programs {
    shadow: GlesPixelProgram,
    rounded: GlesTexProgram,
}

impl Effects {
    /// `ready` = 뒤에서 준비하던 그림이 다 됐으니 다시 그리라는 신호 (다른 스레드에서 불린다)
    pub fn new(renderer: &mut GlesRenderer, ready: impl Fn() + Send + 'static) -> Self {
        let programs = Programs { shadow: shadow::program(renderer), rounded: rounded::program(renderer) };
        Self { blur: Blur::new(renderer), wallpaper: Wallpaper::new(ready), tone: Tone::default(), pointer: Pointer::new(), stage: Default::default(), scene: Default::default(), programs }
    }
}

/// 아직 움직이는 중이라 다음 프레임도 그려야 하는 것
pub struct Moving {
    pub scene: bool,
    pub pointer: bool,
    /// 바탕화면 그림이 다 준비돼 있다
    pub painted: bool,
    /// 그리기가 끝나는 때 (모니터에 바로 낼 때 기다린다)
    #[cfg_attr(not(feature = "tty"), allow(dead_code))]
    pub sync: Option<SyncPoint>,
}

/// 한 프레임. scene_dirty = 지난 프레임 뒤로 화면 내용이 바뀌었나 (false 면 포인터만)
pub fn render(
    renderer: &mut GlesRenderer,
    fb: &mut GlesTarget<'_>,
    damage: &mut OutputDamageTracker,
    fx: &mut Effects,
    state: &Seon,
    output: &Output,
    scene_dirty: bool,
) -> Moving {
    let now = Instant::now();
    let settings = &state.settings;
    let scale = Scale::from(output.current_scale().fractional_scale());
    let area = output.current_mode().map_or((1, 1).into(), |m| m.size);
    let mut moving = fx.wallpaper.update(renderer, settings.wallpaper, settings.mode, area, settings.animations, now);
    let tone = fx.tone.update(settings, now);
    moving |= tone.moving;
    let wallpaper = |r: &GlesRenderer| fx.wallpaper.elements(r, output_size(output), now);

    let asking = state.ask().is_some_and(|l| plate::has_content(&l));
    let cover = fx.stage.update(asking, state.curtain, settings.animations, now);
    moving |= cover.moving;
    let scene = fx.scene.update(state.login.desktop, state.login.pause(), settings.animations, scale.x, now);
    moving |= scene.moving;
    let desk = Desk { now, alpha: cover.desk * scene.window.alpha, offset: scene.window.offset };

    moving |= state.space.elements().any(|w| appear::look(state, w, now).moving);

    // 셸 레이어마다: 지금 보이는 정도와 판
    let top: Vec<_> = layers(output, &[Layer::Overlay, Layer::Top])
        .into_iter()
        .map(|layer| {
            let mut look = plate::look(state, &layer, now);
            moving |= look.moving;
            let place = match layer.namespace() {
                "seon-panel" => scene.bar,
                "seon-dock" => scene.dock,
                crate::login::LAYER | crate::setup::LAYER => VISIBLE,
                _ => plate::Look { offset: 0.0, ..scene.window },
            };
            look.alpha *= cover.desk * place.alpha;
            look.offset += place.offset;
            let plates = plate::plates(state, output, &layer, look);
            (layer, look, plates)
        })
        .collect();

    // 그림이 아직 준비되지 않았을 때 보이는 색
    let clear = tone.palette.surface_1;
    let clear = Color32F::new(clear.0 as f32 / 255.0, clear.1 as f32 / 255.0, clear.2 as f32 / 255.0, 1.0);

    // 블러가 필요한 판이 있으면, 그 아래 장면을 흐린 텍스처로 준비 (포인터만 움직였으면 지난번 것 그대로)
    let blur_on = tone.blur > 0.0 && top.iter().any(|(_, _, plates)| !plates.is_empty());
    if blur_on && scene_dirty {
        fx.blur.capture(renderer, output, clear, |r, s| below(r, &fx.programs, &tone.palette, &wallpaper, state, output, s, desk));
    }

    // 끝나는 화면에는 포인터도 없다
    let (mut elems, spinning) = if state.curtain == Curtain::None { fx.pointer.elements(renderer, state, scale, now) } else { (vec![], false) };
    let size = output_size(output);
    elems.extend(fx.stage.logo(renderer, &cover, size, scale).map(Elem::from));
    elems.extend(fx.stage.black(&cover, size, scale).map(Elem::from));
    // 확인 창은 막보다 앞에, 나머지는 뒤에
    let (ask, rest): (Vec<_>, Vec<_>) = top.iter().partition(|(layer, ..)| layer.namespace() == crate::wm::ASK);
    let mut scrim = fx.stage.scrim(&cover, &tone.palette, size, scale).map(Elem::from);
    let split = ask.len();
    for (i, (layer, look, plates)) in ask.into_iter().chain(rest).enumerate() {
        let front = i < split;
        if !front {
            elems.extend(scrim.take());
        }
        elems.extend(layer_elems(renderer, output, layer, scale, *look).into_iter().map(Elem::from));
        if blur_on {
            // 확인 창 뒤의 흐린 그림도 막만큼 어둡게
            let dim = if front { tone.palette.scrim.faded(cover.scrim) } else { tone.palette.scrim.faded(0.0) };
            elems.extend(plates.iter().filter_map(|p| fx.blur.patch(renderer, output, p, tone.blur, dim)).map(Elem::from));
        }
        elems.extend(plates.iter().filter_map(|p| plate_shadow(&fx.programs, &tone.palette, p)).map(Elem::from));
    }
    elems.extend(scrim);
    elems.extend(below(renderer, &fx.programs, &tone.palette, &wallpaper, state, output, scale, desk));

    let sync = match damage.render_output(renderer, fb, 0, &elems, clear) {
        Ok(done) => Some(done.sync),
        Err(e) => {
            tracing::warn!("render failed: {e:?}");
            None
        }
    };
    Moving { scene: moving, pointer: spinning, painted: fx.wallpaper.settled(now), sync }
}

/// 창들을 어느 때의 모습으로, 얼마나 옅게 (끝나는 화면)
#[derive(Clone, Copy)]
struct Desk {
    now: Instant,
    alpha: f32,
    /// 아래로 밀린 정도 (로그인·로그아웃)
    offset: f32,
}

/// 창(+타이틀바) + Bottom/Background 레이어 + 바탕화면 (블러의 재료이기도 함)
fn below(
    renderer: &mut GlesRenderer,
    programs: &Programs,
    palette: &Palette,
    wallpaper: &impl Fn(&GlesRenderer) -> Vec<TextureRenderElement<GlesTexture>>,
    state: &Seon,
    output: &Output,
    scale: Scale<f64>,
    desk: Desk,
) -> Vec<Elem> {
    let mut elems: Vec<Elem> = vec![];
    // 앞(위) 창부터
    for window in state.space.elements().rev() {
        let Some(geo) = state.space.element_geometry(window) else { continue };
        let mut look = appear::look(state, window, desk.now);
        look.alpha *= desk.alpha;
        look.offset += desk.offset;
        if look.alpha <= 0.0 {
            continue;
        }
        let rise = Point::from((0, (look.offset as f64 * scale.y).round() as i32));
        let loc = (geo.loc - window.geometry().loc).to_physical_precise_round(scale) + rise;
        let surfaces = window.render_elements::<WaylandSurfaceRenderElement<_>>(renderer, loc, scale, look.alpha);
        // 스스로 그리는 창(CSD)은 모서리·그림자도 앱이 그린다
        if !decorations::is_decorated(window) {
            elems.extend(surfaces.into_iter().map(Elem::from));
            continue;
        }
        let title = decorations::TITLE_H;
        let frame = Rectangle::new(geo.loc - Point::from((0, title)), (geo.size.w, geo.size.h + title).into());
        let mut at: Rectangle<i32, Physical> = frame.to_physical_precise_round(scale);
        at.loc += rise;
        let main = Id::from_wayland_resource(window.toplevel().unwrap().wl_surface());
        for s in surfaces {
            // 본문 표면만 둥글게 (팝업 등은 그대로)
            elems.push(if *s.id() == main {
                let radius = (seon_theme::window::RADIUS * scale.x) as f32;
                Rounded { inner: s, program: programs.rounded.clone(), frame: at, radius }.into()
            } else {
                s.into()
            });
        }
        if geo.size.w > 0 {
            elems.extend(decorations::titlebar(renderer, state, window, geo, scale, look).map(Elem::from));
        }
        let style = shadow::Style { opacity: look.alpha, ..shadow::Style::window(palette) };
        let frame = Rectangle::new(frame.loc + Point::from((0, look.offset.round() as i32)), frame.size);
        elems.push(shadow::window(&programs.shadow, window.user_data(), frame, style).into());
    }
    for layer in layers(output, &[Layer::Bottom, Layer::Background]) {
        elems.extend(layer_elems(renderer, output, &layer, scale, VISIBLE).into_iter().map(Elem::from));
    }
    elems.extend(wallpaper(renderer).into_iter().map(Elem::from));
    elems
}

const VISIBLE: plate::Look = plate::Look { alpha: 1.0, offset: 0.0, moving: false };

/// 판 그림자
fn plate_shadow(programs: &Programs, p: &Palette, plate: &plate::Plate) -> Option<PixelShaderElement> {
    let one = |s: Shadow| [s, Shadow { color: s.color.alpha(0.0), ..s }];
    let shadows = match plate.shade? {
        Shade::Float => one(p.shadow_float),
        Shade::Dock => one(p.shadow_dock.mix(p.shadow_float, plate.lift)),
        Shade::Tip => one(p.shadow_tip),
        Shade::Window => p.shadow_window,
        Shade::None => return None,
    };
    let r = plate.rect;
    let style = shadow::Style::float(shadows, plate.radius, plate.alpha);
    Some(shadow::element(&programs.shadow, plate.bounds(0.0), (r.x, r.y, r.w, r.h), style))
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

/// 레이어 표면. look 만큼 옅고 밀려서
fn layer_elems(
    renderer: &mut GlesRenderer,
    output: &Output,
    layer: &LayerSurface,
    scale: Scale<f64>,
    look: plate::Look,
) -> Vec<WaylandSurfaceRenderElement<GlesRenderer>> {
    let Some(geo) = layer_map_for_output(output).layer_geometry(layer) else { return vec![] };
    if look.alpha <= 0.0 {
        return vec![];
    }
    let mut loc: Point<i32, Physical> = geo.loc.to_physical_precise_round(scale);
    loc.y += (look.offset as f64 * scale.y).round() as i32;
    layer.render_elements(renderer, loc, scale, look.alpha)
}
