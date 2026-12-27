//! 모드별 색. 값은 design/tokens.css 의 :root(어두움) / [data-theme="light"](밝음) 그대로.

use crate::Rgba;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    // 강조 (시드: 인디고)
    pub primary: Rgba,
    pub on_primary: Rgba,
    pub primary_container: Rgba,
    pub on_primary_container: Rgba,
    pub secondary_container: Rgba,
    pub on_secondary_container: Rgba,

    // 표면: 숫자가 클수록 앞
    pub surface: Rgba,
    pub surface_1: Rgba,
    pub surface_2: Rgba,
    pub surface_3: Rgba,
    pub surface_4: Rgba,
    pub on_surface: Rgba,
    pub on_surface_variant: Rgba,
    pub outline: Rgba,
    /// macOS 식 얇은 테두리
    pub hairline: Rgba,
    /// 독의 구분선
    pub separator: Rgba,

    /// 반투명 재질: 패널·독 / 메뉴 / 블러가 꺼졌을 때
    pub material: Rgba,
    pub material_strong: Rgba,
    pub material_solid: Rgba,

    /// 상태 레이어 (M3): 호버 / 누름
    pub hover: Rgba,
    pub pressed: Rgba,
    /// 열려 있는 것 (제어센터가 열린 동안 상단바 상태 알약)
    pub active: Rgba,
    /// 런처에서 고른 것
    pub picked: Rgba,
    /// 입력 칸 안의 흐린 글자 (on_surface_variant 보다 조금 또렷)
    pub hint: Rgba,

    /// 확인 창 뒤를 어둡게
    pub scrim: Rgba,

    /// 창 그림자 (큰 것 + 가까운 것) / 떠 있는 것(메뉴, 제어센터) / 독 / 이름표
    pub shadow_window: [Shadow; 2],
    pub shadow_float: Shadow,
    pub shadow_dock: Shadow,
    pub shadow_tip: Shadow,
}

/// CSS box-shadow: 0 {y}px {blur}px {color}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub y: f32,
    pub blur: f32,
    pub color: Rgba,
}

impl Shadow {
    pub fn mix(self, b: Shadow, t: f32) -> Shadow {
        let l = |x: f32, y: f32| x + (y - x) * t;
        Shadow { y: l(self.y, b.y), blur: l(self.blur, b.blur), color: self.color.mix(b.color, t) }
    }
}

impl Palette {
    /// 두 모드 사이 (t = 0 → a, 1 → b)
    pub fn mix(a: &Palette, b: &Palette, t: f32) -> Palette {
        Palette {
            primary: a.primary.mix(b.primary, t),
            on_primary: a.on_primary.mix(b.on_primary, t),
            primary_container: a.primary_container.mix(b.primary_container, t),
            on_primary_container: a.on_primary_container.mix(b.on_primary_container, t),
            secondary_container: a.secondary_container.mix(b.secondary_container, t),
            on_secondary_container: a.on_secondary_container.mix(b.on_secondary_container, t),
            surface: a.surface.mix(b.surface, t),
            surface_1: a.surface_1.mix(b.surface_1, t),
            surface_2: a.surface_2.mix(b.surface_2, t),
            surface_3: a.surface_3.mix(b.surface_3, t),
            surface_4: a.surface_4.mix(b.surface_4, t),
            on_surface: a.on_surface.mix(b.on_surface, t),
            on_surface_variant: a.on_surface_variant.mix(b.on_surface_variant, t),
            outline: a.outline.mix(b.outline, t),
            hairline: a.hairline.mix(b.hairline, t),
            separator: a.separator.mix(b.separator, t),
            material: a.material.mix(b.material, t),
            material_strong: a.material_strong.mix(b.material_strong, t),
            material_solid: a.material_solid.mix(b.material_solid, t),
            hover: a.hover.mix(b.hover, t),
            pressed: a.pressed.mix(b.pressed, t),
            active: a.active.mix(b.active, t),
            picked: a.picked.mix(b.picked, t),
            hint: a.hint.mix(b.hint, t),
            scrim: a.scrim.mix(b.scrim, t),
            shadow_window: [a.shadow_window[0].mix(b.shadow_window[0], t), a.shadow_window[1].mix(b.shadow_window[1], t)],
            shadow_float: a.shadow_float.mix(b.shadow_float, t),
            shadow_dock: a.shadow_dock.mix(b.shadow_dock, t),
            shadow_tip: a.shadow_tip.mix(b.shadow_tip, t),
        }
    }

    /// 모든 색을 옅게 (한 덩어리가 통째로 나타나거나 사라질 때)
    pub fn faded(&self, k: f32) -> Palette {
        Palette {
            primary: self.primary.faded(k),
            on_primary: self.on_primary.faded(k),
            primary_container: self.primary_container.faded(k),
            on_primary_container: self.on_primary_container.faded(k),
            secondary_container: self.secondary_container.faded(k),
            on_secondary_container: self.on_secondary_container.faded(k),
            surface: self.surface.faded(k),
            surface_1: self.surface_1.faded(k),
            surface_2: self.surface_2.faded(k),
            surface_3: self.surface_3.faded(k),
            surface_4: self.surface_4.faded(k),
            on_surface: self.on_surface.faded(k),
            on_surface_variant: self.on_surface_variant.faded(k),
            outline: self.outline.faded(k),
            hairline: self.hairline.faded(k),
            separator: self.separator.faded(k),
            material: self.material.faded(k),
            material_strong: self.material_strong.faded(k),
            material_solid: self.material_solid.faded(k),
            hover: self.hover.faded(k),
            pressed: self.pressed.faded(k),
            active: self.active.faded(k),
            picked: self.picked.faded(k),
            hint: self.hint.faded(k),
            scrim: self.scrim.faded(k),
            ..*self
        }
    }
}

const fn hex(v: u32) -> Rgba {
    Rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, 1.0)
}

pub const DARK: Palette = Palette {
    primary: hex(0xb4c0ff),
    on_primary: hex(0x1b2a6b),
    primary_container: hex(0x33428a),
    on_primary_container: hex(0xdde1ff),
    secondary_container: hex(0x3d3f55),
    on_secondary_container: hex(0xe0e0f9),
    surface: hex(0x121318),
    surface_1: hex(0x1a1b21),
    surface_2: hex(0x1f2027),
    surface_3: hex(0x292a32),
    surface_4: hex(0x34353d),
    on_surface: hex(0xe4e2ea),
    on_surface_variant: hex(0xa9aab6),
    outline: hex(0x8d8e99),
    hairline: Rgba(255, 255, 255, 0.08),
    separator: Rgba(255, 255, 255, 0.16),
    material: Rgba(30, 31, 40, 0.58),
    material_strong: Rgba(36, 37, 46, 0.78),
    material_solid: Rgba(30, 31, 40, 0.96),
    hover: Rgba(0xe4, 0xe2, 0xea, 0.08),
    pressed: Rgba(0xe4, 0xe2, 0xea, 0.12),
    active: Rgba(0xe4, 0xe2, 0xea, 0.2),
    picked: Rgba(0xe4, 0xe2, 0xea, 0.16),
    hint: hex(0xb9bac5),
    scrim: Rgba(0, 0, 0, 0.32),
    shadow_window: [Shadow { y: 24.0, blur: 60.0, color: Rgba(0, 0, 0, 0.45) }, Shadow { y: 2.0, blur: 8.0, color: Rgba(0, 0, 0, 0.3) }],
    shadow_float: Shadow { y: 12.0, blur: 32.0, color: Rgba(0, 0, 0, 0.35) },
    shadow_dock: Shadow { y: 4.0, blur: 16.0, color: Rgba(0, 0, 0, 0.22) },
    shadow_tip: Shadow { y: 1.0, blur: 4.0, color: Rgba(0, 0, 0, 0.14) },
};

pub const LIGHT: Palette = Palette {
    primary: hex(0x4656a8),
    on_primary: hex(0xffffff),
    primary_container: hex(0xdde1ff),
    on_primary_container: hex(0x001257),
    secondary_container: hex(0xe0e0f9),
    on_secondary_container: hex(0x191a2c),
    surface: hex(0xf6f5fb),
    surface_1: hex(0xf0eff5),
    surface_2: hex(0xeae9f0),
    surface_3: hex(0xe4e3ea),
    surface_4: hex(0xdedde4),
    on_surface: hex(0x1b1b21),
    on_surface_variant: hex(0x5d5e69),
    outline: hex(0x767680),
    hairline: Rgba(0, 0, 0, 0.08),
    separator: Rgba(0, 0, 0, 0.16),
    material: Rgba(246, 245, 251, 0.62),
    material_strong: Rgba(250, 249, 255, 0.82),
    material_solid: Rgba(246, 245, 251, 0.97),
    hover: Rgba(27, 27, 33, 0.06),
    pressed: Rgba(27, 27, 33, 0.10),
    active: Rgba(27, 27, 33, 0.15),
    picked: Rgba(27, 27, 33, 0.11),
    hint: hex(0x4d4e59),
    scrim: Rgba(20, 22, 40, 0.2),
    shadow_window: [Shadow { y: 24.0, blur: 60.0, color: Rgba(30, 30, 60, 0.22) }, Shadow { y: 2.0, blur: 8.0, color: Rgba(30, 30, 60, 0.12) }],
    shadow_float: Shadow { y: 12.0, blur: 32.0, color: Rgba(30, 30, 60, 0.18) },
    shadow_dock: Shadow { y: 4.0, blur: 16.0, color: Rgba(30, 30, 60, 0.14) },
    shadow_tip: Shadow { y: 1.0, blur: 4.0, color: Rgba(0, 0, 0, 0.14) },
};
