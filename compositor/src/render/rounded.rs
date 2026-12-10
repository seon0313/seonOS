//! 창 본문 모서리 둥글게: 창 표면을 감싸서, 그릴 때만 기본 텍스처 셰이더를 rounded.frag 로 바꾼다.

use smithay::{
    backend::renderer::{
        element::{surface::WaylandSurfaceRenderElement, Element, Id, Kind, RenderElement, UnderlyingStorage},
        gles::{GlesError, GlesFrame, GlesRenderer, GlesTexProgram, Uniform, UniformName, UniformType},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Point, Rectangle, Scale},
};

pub fn program(renderer: &mut GlesRenderer) -> GlesTexProgram {
    let names = [
        UniformName::new("origin", UniformType::_2f),
        UniformName::new("dst", UniformType::_2f),
        UniformName::new("frame", UniformType::_2f),
        UniformName::new("radius", UniformType::_1f),
    ];
    renderer.compile_custom_texture_shader(include_str!("rounded.frag"), &names).expect("rounded shader")
}

pub struct Rounded {
    pub inner: WaylandSurfaceRenderElement<GlesRenderer>,
    pub program: GlesTexProgram,
    /// 창 틀 (타이틀바 포함), 화면 픽셀
    pub frame: Rectangle<i32, Physical>,
    /// 화면 픽셀
    pub radius: f32,
}

impl Element for Rounded {
    fn id(&self) -> &Id {
        self.inner.id()
    }
    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.inner.src()
    }
    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }
    fn location(&self, scale: Scale<f64>) -> Point<i32, Physical> {
        self.inner.location(scale)
    }
    fn transform(&self) -> smithay::utils::Transform {
        self.inner.transform()
    }
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }
    /// 모서리가 투명해졌으니 불투명 영역은 없다고 한다 (뒤 그림자·바탕이 보이게)
    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::default()
    }
    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }
    fn kind(&self) -> Kind {
        self.inner.kind()
    }
}

impl RenderElement<GlesRenderer> for Rounded {
    fn draw(&self, frame: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>, damage: &[Rectangle<i32, Physical>], _opaque: &[Rectangle<i32, Physical>]) -> Result<(), GlesError> {
        let origin = dst.loc - self.frame.loc;
        let uniforms = vec![
            Uniform::new("origin", (origin.x as f32, origin.y as f32)),
            Uniform::new("dst", (dst.size.w as f32, dst.size.h as f32)),
            Uniform::new("frame", (self.frame.size.w as f32, self.frame.size.h as f32)),
            Uniform::new("radius", self.radius),
        ];
        frame.override_default_tex_program(self.program.clone(), uniforms);
        let result = RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, &[]);
        frame.clear_tex_program_override();
        result
    }

    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None // 직접 스캔아웃하면 모서리가 안 잘리므로
    }
}
