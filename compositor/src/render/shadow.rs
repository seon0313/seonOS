//! 그림자 + 테두리 (CSS box-shadow). 창·독 아래에 까는 픽셀 셰이더 조각, 대상마다 캐시.

use std::cell::RefCell;

use seon_theme::{Rgba, Shadow};
use smithay::{
    backend::renderer::{
        element::Kind,
        gles::{element::PixelShaderElement, GlesPixelProgram, GlesRenderer, Uniform, UniformName, UniformType},
    },
    utils::{user_data::UserDataMap, Logical, Point, Rectangle, Size},
};

/// 그림자가 퍼질 여백 (가장 큰 그림자: 아래 24 + 번짐 60)
const SPREAD: i32 = 90;

pub fn program(renderer: &mut GlesRenderer) -> GlesPixelProgram {
    let names = [
        UniformName::new("area", UniformType::_2f),
        UniformName::new("rect", UniformType::_4f),
        UniformName::new("radius", UniformType::_1f),
        UniformName::new("offset0", UniformType::_2f),
        UniformName::new("color0", UniformType::_4f),
        UniformName::new("offset1", UniformType::_2f),
        UniformName::new("color1", UniformType::_4f),
        UniformName::new("border", UniformType::_4f),
    ];
    renderer.compile_custom_pixel_shader(include_str!("shadow.frag"), &names).expect("shadow shader")
}

/// 그림자 모양: 둥근 반경, 그림자 1~2겹, 테두리 색 (없으면 투명)
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub radius: f32,
    pub shadows: [Shadow; 2],
    pub border: Rgba,
    /// 전체 투명도 (나타나는 애니메이션용)
    pub opacity: f32,
}

impl Style {
    /// 창 (`.window`): 그림자 2겹 + 얇은 테두리
    pub fn window(p: &seon_theme::Palette) -> Self {
        Self { radius: seon_theme::window::RADIUS as f32, shadows: p.shadow_window, border: p.hairline, opacity: 1.0 }
    }
    /// 떠 있는 것 (독, 메뉴: `--shadow-float`). 테두리는 앱이 그린다
    pub fn float(p: &seon_theme::Palette, radius: f32) -> Self {
        let none = Shadow { color: Rgba(0, 0, 0, 0.0), ..p.shadow_float };
        Self { radius, shadows: [p.shadow_float, none], border: Rgba(0, 0, 0, 0.0), opacity: 1.0 }
    }
}

type Cache = RefCell<Option<(Style, Rectangle<i32, Logical>, PixelShaderElement)>>;

/// frame = 그림자를 드리울 모양 (창이면 타이틀바 포함) 논리 좌표. data = 캐시를 둘 곳 (창·레이어)
pub fn element(program: &GlesPixelProgram, data: &UserDataMap, frame: Rectangle<i32, Logical>, style: Style) -> PixelShaderElement {
    data.insert_if_missing(Cache::default);
    let mut cache = data.get::<Cache>().unwrap().borrow_mut();
    let area = Rectangle::new(frame.loc - Point::from((SPREAD, SPREAD)), frame.size + Size::from((2 * SPREAD, 2 * SPREAD)));
    match cache.as_mut() {
        // 크기·모양이 같으면 위치만 옮긴다 (다시 그릴 필요 없음)
        Some((s, f, elem)) if *s == style && f.size == frame.size => {
            elem.resize(area, None);
            elem.clone()
        }
        _ => {
            let elem = PixelShaderElement::new(program.clone(), area, None, style.opacity, uniforms(style, frame, area), Kind::Unspecified);
            *cache = Some((style, frame, elem.clone()));
            elem
        }
    }
}

fn rgba(c: Rgba) -> (f32, f32, f32, f32) {
    (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0, c.3)
}

fn uniforms(style: Style, frame: Rectangle<i32, Logical>, area: Rectangle<i32, Logical>) -> Vec<Uniform<'static>> {
    let [s0, s1] = style.shadows;
    vec![
        Uniform::new("area", (area.size.w as f32, area.size.h as f32)),
        Uniform::new("rect", (SPREAD as f32, SPREAD as f32, frame.size.w as f32, frame.size.h as f32)),
        Uniform::new("radius", style.radius),
        Uniform::new("offset0", (s0.y, s0.blur)),
        Uniform::new("color0", rgba(s0.color)),
        Uniform::new("offset1", (s1.y, s1.blur)),
        Uniform::new("color1", rgba(s1.color)),
        Uniform::new("border", rgba(style.border)),
    ]
}
