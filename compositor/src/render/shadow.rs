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
    /// 떠 있는 판 (독, 메뉴, 제어센터). 테두리는 앱이 그린다
    pub fn float(shadow: Shadow, radius: f32, opacity: f32) -> Self {
        let none = Shadow { color: Rgba(0, 0, 0, 0.0), ..shadow };
        Self { radius, shadows: [shadow, none], border: Rgba(0, 0, 0, 0.0), opacity }
    }

    /// 그림자가 퍼질 여백
    fn spread(&self) -> i32 {
        self.shadows.iter().map(|s| (s.y + s.blur * 1.1).ceil() as i32).max().unwrap_or(0) + 1
    }
}

type Cache = RefCell<Option<(Style, Rectangle<i32, Logical>, PixelShaderElement)>>;

/// 창 그림자. frame = 타이틀바를 포함한 창 틀. data = 캐시를 둘 곳 (창)
pub fn window(program: &GlesPixelProgram, data: &UserDataMap, frame: Rectangle<i32, Logical>, style: Style) -> PixelShaderElement {
    data.insert_if_missing(Cache::default);
    let mut cache = data.get::<Cache>().unwrap().borrow_mut();
    match cache.as_mut() {
        // 크기·모양이 같으면 위치만 옮긴다 (다시 그릴 필요 없음)
        Some((s, f, elem)) if *s == style && f.size == frame.size => {
            elem.resize(area(frame, &style), None);
            elem.clone()
        }
        _ => {
            let (l, s) = (frame.loc, frame.size);
            let elem = element(program, frame, (l.x as f32, l.y as f32, s.w as f32, s.h as f32), style);
            *cache = Some((style, frame, elem.clone()));
            elem
        }
    }
}

/// 판 그림자. bounds = 판을 덮는 정수 사각형, rect = 판 (소수 좌표 그대로)
pub fn element(program: &GlesPixelProgram, bounds: Rectangle<i32, Logical>, rect: (f32, f32, f32, f32), style: Style) -> PixelShaderElement {
    let area = area(bounds, &style);
    let [s0, s1] = style.shadows;
    let uniforms = vec![
        Uniform::new("area", (area.size.w as f32, area.size.h as f32)),
        Uniform::new("rect", (rect.0 - area.loc.x as f32, rect.1 - area.loc.y as f32, rect.2, rect.3)),
        Uniform::new("radius", style.radius),
        Uniform::new("offset0", (s0.y, s0.blur)),
        Uniform::new("color0", rgba(s0.color)),
        Uniform::new("offset1", (s1.y, s1.blur)),
        Uniform::new("color1", rgba(s1.color)),
        Uniform::new("border", rgba(style.border)),
    ];
    PixelShaderElement::new(program.clone(), area, None, style.opacity, uniforms, Kind::Unspecified)
}

fn area(frame: Rectangle<i32, Logical>, style: &Style) -> Rectangle<i32, Logical> {
    let m = style.spread();
    Rectangle::new(frame.loc - Point::from((m, m)), frame.size + Size::from((2 * m, 2 * m)))
}

fn rgba(c: Rgba) -> (f32, f32, f32, f32) {
    (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0, c.3)
}
