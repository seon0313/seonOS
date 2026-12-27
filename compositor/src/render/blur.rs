//! 반투명 재질 뒤 블러 (CSS `backdrop-filter: blur(28px) saturate(1.7)` 와 같은 모양).
//!
//! 1. 셸 레이어 아래 장면을 1/4 크기 텍스처에 그린다 (`capture`)
//! 2. 가로·세로로 한 번씩 가우시안 (blur.frag)
//! 3. 판마다 그 텍스처에서 잘라 채도를 올리고 둥근 모서리로 자른다 (`patch`, plate.frag)

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            damage::OutputDamageTracker,
            element::{texture::TextureRenderElement, Id, Kind},
            gles::{element::TextureShaderElement, GlesError, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType},
            Bind, Color32F, Frame, Offscreen, Renderer, Texture,
        },
    },
    output::Output,
    utils::{Buffer, Physical, Point, Rectangle, Scale, Size, Transform},
};

use seon_theme::Rgba;

use super::{plate::Plate, Elem};

/// 장면을 몇 분의 1 크기로 그릴지
const DOWNSCALE: f64 = 4.0;
/// 번짐 (논리 픽셀, CSS blur() 의 값)
const SIGMA: f64 = 28.0;

pub struct Blur {
    gauss: GlesTexProgram,
    plate: GlesTexProgram,
    /// 장면 → (가로) → 중간 → (세로) → 장면
    textures: Option<[GlesTexture; 2]>,
}

impl Blur {
    pub fn new(renderer: &mut GlesRenderer) -> Self {
        let vec2 = |name| UniformName::new(name, UniformType::_2f);
        let gauss = renderer.compile_custom_texture_shader(include_str!("blur.frag"), &[vec2("step"), vec2("texel")]).expect("blur shader");
        let uniforms = [
            vec2("texel"),
            UniformName::new("area", UniformType::_4f),
            vec2("size"),
            UniformName::new("rect", UniformType::_4f),
            UniformName::new("radius", UniformType::_1f),
            UniformName::new("dim", UniformType::_4f),
        ];
        let plate = renderer.compile_custom_texture_shader(include_str!("plate.frag"), &uniforms).expect("plate shader");
        Self { gauss, plate, textures: None }
    }

    /// 아래 장면을 작게 그려서 흐리게 해 둔다
    pub fn capture(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        clear: Color32F,
        below: impl FnOnce(&mut GlesRenderer, Scale<f64>) -> Vec<Elem>,
    ) {
        let full = output.current_mode().unwrap().size;
        let small: Size<i32, Buffer> = (((full.w as f64 / DOWNSCALE) as i32).max(1), ((full.h as f64 / DOWNSCALE) as i32).max(1)).into();
        if self.textures.as_ref().is_none_or(|t| t[0].size() != small) {
            let mut make = || renderer.create_buffer(Fourcc::Abgr8888, small).ok();
            self.textures = make().zip(make()).map(|(a, b)| [a, b]);
        }
        let Some([scene, half]) = self.textures.as_mut() else { return };

        let scale = Scale::from(output.current_scale().fractional_scale() / DOWNSCALE);
        let elems = below(renderer, scale);
        let physical: Size<i32, Physical> = (small.w, small.h).into();
        {
            let Ok(mut target) = renderer.bind(scene) else { return };
            let _ = OutputDamageTracker::new(physical, scale, Transform::Normal).render_output(renderer, &mut target, 0, &elems, clear);
        }
        // 표본 29개가 ±3σ 를 덮는 간격
        let step = SIGMA * scale.x * 3.0 / 14.0;
        let (x, y) = ((step / small.w as f64) as f32, (step / small.h as f64) as f32);
        let done = pass(&self.gauss, renderer, scene, half, (x, 0.0)).and_then(|_| pass(&self.gauss, renderer, half, scene, (0.0, y)));
        if let Err(e) = done {
            tracing::warn!("blur failed: {e}");
        }
    }

    /// 판 뒤에 깔 흐린 조각. strength = 블러를 켜고 끄는 동안의 진하기, dim = 판과 장면 사이의 막 (확인 창)
    pub fn patch(&self, renderer: &GlesRenderer, output: &Output, plate: &Plate, strength: f32, dim: Rgba) -> Option<TextureShaderElement> {
        let texture = self.textures.as_ref()?[0].clone();
        let scale = output.current_scale().fractional_scale();
        let bounds = plate.bounds(0.0);
        let k = scale / DOWNSCALE;
        let src = Rectangle::new((bounds.loc.x as f64 * k, bounds.loc.y as f64 * k).into(), (bounds.size.w as f64 * k, bounds.size.h as f64 * k).into());
        let loc: Point<f64, Physical> = bounds.loc.to_f64().to_physical(Scale::from(scale));

        let (tw, th) = (texture.size().w as f32, texture.size().h as f32);
        let r = plate.rect;
        let s = scale as f32;
        let uniforms = vec![
            Uniform::new("texel", (1.0 / tw, 1.0 / th)),
            Uniform::new("area", (src.loc.x as f32 / tw, src.loc.y as f32 / th, src.size.w as f32 / tw, src.size.h as f32 / th)),
            Uniform::new("size", (bounds.size.w as f32 * s, bounds.size.h as f32 * s)),
            Uniform::new("rect", ((r.x - bounds.loc.x as f32) * s, (r.y - bounds.loc.y as f32) * s, r.w * s, r.h * s)),
            Uniform::new("radius", plate.radius * s),
            Uniform::new("dim", (dim.0 as f32 / 255.0, dim.1 as f32 / 255.0, dim.2 as f32 / 255.0, dim.3)),
        ];
        let inner = TextureRenderElement::from_static_texture(
            Id::new(),
            renderer.context_id(),
            loc,
            texture,
            1,
            Transform::Normal,
            Some(plate.alpha * strength),
            Some(src),
            Some(bounds.size),
            None,
            Kind::Unspecified,
        );
        Some(TextureShaderElement::new(inner, self.plate.clone(), uniforms))
    }
}

/// from 을 한 방향으로 흐리게 해서 to 에
fn pass(program: &GlesTexProgram, renderer: &mut GlesRenderer, from: &GlesTexture, to: &mut GlesTexture, step: (f32, f32)) -> Result<(), GlesError> {
    let size = from.size();
    let area: Rectangle<i32, Physical> = Rectangle::from_size((size.w, size.h).into());
    let mut target = renderer.bind(to)?;
    let mut frame = renderer.render(&mut target, area.size, Transform::Normal)?;
    let src = Rectangle::from_size(size).to_f64();
    let uniforms = [Uniform::new("step", step), Uniform::new("texel", (1.0 / size.w as f32, 1.0 / size.h as f32))];
    frame.render_texture_from_to(from, src, area, &[area], &[area], Transform::Normal, 1.0, Some(program), &uniforms)?;
    let _ = frame.finish()?;
    Ok(())
}
