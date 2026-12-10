//! 반투명 블러: 레이어 뒤 장면을 작게 그린 뒤(1차 블러) 가우시안 셰이더로 흐리게 + 둥근 모서리.

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            damage::OutputDamageTracker,
            element::{texture::TextureRenderElement, Id, Kind},
            gles::{element::TextureShaderElement, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType},
            Bind, Offscreen, Renderer,
        },
    },
    desktop::{layer_map_for_output, LayerSurface},
    output::Output,
    utils::{Physical, Point, Rectangle, Scale, Size, Transform},
};

use super::{Elem, BG_COLOR};


/// 블러를 받을 레이어와 모양. 레이어 앱 쪽 배경 모양과 맞춘다 (seon-theme)
pub struct Target {
    namespace: &'static str,
    radius: f32,
    /// 모서리 곡선 지수: 2 = 원호, 클수록 스쿼클에 가까움
    corner: f32,
}

const TARGETS: &[Target] = &[
    Target { namespace: "seon-panel", radius: 0.0, corner: 2.0 },
    Target { namespace: "seon-dock", radius: seon_theme::dock::RADIUS, corner: seon_theme::dock::CORNER },
    Target { namespace: "seon-menu", radius: seon_theme::radius::MD, corner: 2.0 },
    Target { namespace: "launcher", radius: 12.0, corner: 2.0 },
];
/// 장면을 몇 분의 1 크기로 그릴지 (클수록 더 흐리고 빠름)
const DOWNSCALE: f64 = 4.0;

pub fn target(layer: &LayerSurface) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.namespace == layer.namespace())
}

pub struct Blur {
    program: GlesTexProgram,
    texture: Option<GlesTexture>,
}

impl Blur {
    pub fn new(renderer: &mut GlesRenderer) -> Self {
        let uniforms = [
            UniformName::new("texel", UniformType::_2f),
            UniformName::new("rect", UniformType::_4f),
            UniformName::new("size", UniformType::_2f),
            UniformName::new("radius", UniformType::_1f),
            UniformName::new("corner", UniformType::_1f),
        ];
        let program = renderer.compile_custom_texture_shader(include_str!("blur.frag"), &uniforms).expect("blur shader");
        Self { program, texture: None }
    }

    /// 블러 재료: 아래 장면을 1/DOWNSCALE 크기 텍스처에 그린다
    pub fn capture(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        below: impl FnOnce(&mut GlesRenderer, Scale<f64>) -> Vec<Elem>,
    ) {
        let full = output.current_mode().unwrap().size;
        let small: Size<i32, Physical> = ((full.w as f64 / DOWNSCALE) as i32, (full.h as f64 / DOWNSCALE) as i32).into();
        let scale = Scale::from(output.current_scale().fractional_scale() / DOWNSCALE);

        let size_matches = self.texture.as_ref().is_some_and(|t| smithay::backend::renderer::Texture::size(t) == small.to_logical(1).to_buffer(1, Transform::Normal));
        if !size_matches {
            self.texture = renderer.create_buffer(Fourcc::Abgr8888, small.to_logical(1).to_buffer(1, Transform::Normal)).ok();
        }
        let Some(texture) = self.texture.as_mut() else { return };

        let elems = below(renderer, scale);
        let Ok(mut target) = renderer.bind(texture) else { return };
        let _ = OutputDamageTracker::new(small, scale, Transform::Normal).render_output(renderer, &mut target, 0, &elems, BG_COLOR);
    }

    /// 레이어 뒤에 깔 흐린 조각. 블러 대상이 아니면 None. alpha < 1 이면 나타나는 중 (레이어와 같이 움직임)
    pub fn patch(&self, renderer: &GlesRenderer, output: &Output, layer: &LayerSurface, alpha: f32) -> Option<TextureShaderElement> {
        let target = target(layer)?;
        let texture = self.texture.clone()?;
        let geo = layer_map_for_output(output).layer_geometry(layer)?;
        let scale = output.current_scale().fractional_scale();
        let tex_size = smithay::backend::renderer::Texture::size(&texture);

        // 레이어 영역 → 작은 텍스처 안의 좌표
        let k = scale / DOWNSCALE;
        let src = Rectangle::new((geo.loc.x as f64 * k, geo.loc.y as f64 * k).into(), (geo.size.w as f64 * k, geo.size.h as f64 * k).into());
        let mut loc: Point<f64, Physical> = geo.loc.to_f64().to_physical(Scale::from(scale));
        loc.y -= ((1.0 - alpha) as f64 * super::SLIDE * scale).round();

        let inner = TextureRenderElement::from_static_texture(
            Id::new(),
            renderer.context_id(),
            loc,
            texture,
            1,
            Transform::Normal,
            Some(alpha),
            Some(src),
            Some(geo.size),
            None,
            Kind::Unspecified,
        );
        let (tw, th) = (tex_size.w as f32, tex_size.h as f32);
        let uniforms = vec![
            Uniform::new("texel", (1.0 / tw, 1.0 / th)),
            Uniform::new("rect", (src.loc.x as f32 / tw, src.loc.y as f32 / th, src.size.w as f32 / tw, src.size.h as f32 / th)),
            Uniform::new("size", (geo.size.w as f32 * scale as f32, geo.size.h as f32 * scale as f32)),
            Uniform::new("radius", target.radius * scale as f32),
            Uniform::new("corner", target.corner),
        ];
        Some(TextureShaderElement::new(inner, self.program.clone(), uniforms))
    }
}
