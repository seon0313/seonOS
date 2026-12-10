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

    /// 반투명 재질: 패널·독 / 메뉴 / 블러가 꺼졌을 때
    pub material: Rgba,
    pub material_strong: Rgba,
    pub material_solid: Rgba,

    /// 상태 레이어 (M3): 호버 / 누름
    pub hover: Rgba,
    pub pressed: Rgba,

    /// 창 그림자 (큰 것 + 가까운 것) / 떠 있는 것(메뉴, 독)
    pub shadow_window: [Shadow; 2],
    pub shadow_float: Shadow,

    pub wallpaper: Wallpaper,
}

/// CSS box-shadow: 0 {y}px {blur}px {color}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub y: f32,
    pub blur: f32,
    pub color: Rgba,
}

/// 바탕화면: 바탕색 위에 부드러운 원형 그라데이션 3개 (design/desktop.html)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wallpaper {
    pub base: Rgba,
    /// (중심 x, 중심 y — 화면 비율 0~1, 반경 x, 반경 y — 화면 비율, 색)
    pub blobs: [(f32, f32, f32, f32, Rgba); 3],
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
    material: Rgba(30, 31, 40, 0.58),
    material_strong: Rgba(36, 37, 46, 0.78),
    material_solid: Rgba(30, 31, 40, 0.96),
    hover: Rgba(0xe4, 0xe2, 0xea, 0.08),
    pressed: Rgba(0xe4, 0xe2, 0xea, 0.12),
    shadow_window: [Shadow { y: 24.0, blur: 60.0, color: Rgba(0, 0, 0, 0.45) }, Shadow { y: 2.0, blur: 8.0, color: Rgba(0, 0, 0, 0.3) }],
    shadow_float: Shadow { y: 12.0, blur: 32.0, color: Rgba(0, 0, 0, 0.35) },
    wallpaper: Wallpaper {
        base: hex(0x15161c),
        blobs: [
            (0.15, 0.20, 0.625, 0.667, hex(0x3a3f8f)),
            (0.85, 0.80, 0.556, 0.667, hex(0x2c6b78)),
            (0.70, 0.10, 0.486, 0.556, hex(0x6b3a78)),
        ],
    },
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
    material: Rgba(246, 245, 251, 0.62),
    material_strong: Rgba(250, 249, 255, 0.82),
    material_solid: Rgba(246, 245, 251, 0.97),
    hover: Rgba(27, 27, 33, 0.06),
    pressed: Rgba(27, 27, 33, 0.10),
    shadow_window: [Shadow { y: 24.0, blur: 60.0, color: Rgba(30, 30, 60, 0.22) }, Shadow { y: 2.0, blur: 8.0, color: Rgba(30, 30, 60, 0.12) }],
    shadow_float: Shadow { y: 12.0, blur: 32.0, color: Rgba(30, 30, 60, 0.18) },
    wallpaper: Wallpaper {
        base: hex(0xe9e8f2),
        blobs: [
            (0.15, 0.20, 0.625, 0.667, hex(0xb9c0f5)),
            (0.85, 0.80, 0.556, 0.667, hex(0xa9dbe0)),
            (0.70, 0.10, 0.486, 0.556, hex(0xe2c3ea)),
        ],
    },
};
