//! 바탕화면: 팔레트의 바탕색 + 원형 그라데이션 3개를 픽셀 셰이더로 (화면 크기와 상관없이 매끈).
//! 모드가 바뀌면 색만 바꿔 다시 그린다.

use seon_theme::{Mode, Rgba};
use smithay::{
    backend::renderer::{
        element::Kind,
        gles::{element::PixelShaderElement, GlesPixelProgram, GlesRenderer, Uniform, UniformName, UniformType},
    },
    utils::{Logical, Rectangle},
};

/// CSS 그라데이션이 투명해지는 지점 (design/desktop.html 순서대로)
const STOPS: [f32; 3] = [0.6, 0.6, 0.55];

pub struct Wallpaper {
    program: GlesPixelProgram,
    elem: Option<(Mode, PixelShaderElement)>,
}

impl Wallpaper {
    pub fn new(renderer: &mut GlesRenderer) -> Self {
        let mut names = vec![UniformName::new("base", UniformType::_3f)];
        for i in 0..3 {
            names.push(UniformName::new(format!("blob{i}"), UniformType::_4f));
            names.push(UniformName::new(format!("color{i}"), UniformType::_4f));
        }
        let program = renderer.compile_custom_pixel_shader(include_str!("wallpaper.frag"), &names).expect("wallpaper shader");
        Self { program, elem: None }
    }

    /// 화면(area) 크기의 바탕화면 조각
    pub fn element(&mut self, mode: Mode, area: Rectangle<i32, Logical>) -> PixelShaderElement {
        if self.elem.as_ref().is_none_or(|(m, _)| *m != mode) {
            let elem = PixelShaderElement::new(self.program.clone(), area, Some(vec![area]), 1.0, uniforms(mode), Kind::Unspecified);
            self.elem = Some((mode, elem));
        }
        let elem = &mut self.elem.as_mut().unwrap().1;
        elem.resize(area, Some(vec![area]));
        elem.clone()
    }
}

fn rgb(c: Rgba) -> (f32, f32, f32) {
    (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0)
}

fn uniforms(mode: Mode) -> Vec<Uniform<'static>> {
    let w = &mode.palette().wallpaper;
    let mut u = vec![Uniform::new("base", rgb(w.base))];
    for (i, &(x, y, rx, ry, color)) in w.blobs.iter().enumerate() {
        let (r, g, b) = rgb(color);
        u.push(Uniform::new(format!("blob{i}"), (x, y, rx, ry)));
        u.push(Uniform::new(format!("color{i}"), (r, g, b, STOPS[i])));
    }
    u
}
