//! seonOS 공용 아이콘. 모든 아이콘은 같은 디자인 규칙을 따른다:
//!   - 선 끝·모서리 둥글게 (stroke-linecap/linejoin = round)
//!   - 선 두께는 STROKE 기준 (작은 글리프는 GLYPH_STROKE)
//!   - 꺼진/비활성 부분은 같은 색의 낮은 불투명도 (DIM)
//!   - 잉크는 흰색으로 그려지고, 밝은 모드에서는 `ink` 로 글자색으로 바꾼다
//!
//! 상태(신호 세기, 잔량 ...)는 SVG 를 코드로 만들어서 반영한다.

pub mod cursor;
pub mod digits;

pub const STROKE: f64 = 2.3;
pub const GLYPH_STROKE: f64 = 1.5;
/// 잉크(글자색) 자리. 앱이 `ink` 로 모드에 맞는 색으로 바꾼다 (어두우면 흰색, 밝으면 검정)
pub const ON: &str = "rgb(255,255,255)";
pub const DIM: &str = "rgba(255,255,255,0.3)";
const OUTLINE: &str = "rgba(255,255,255,0.45)";
const GREEN: &str = "#34c759";
const RED: &str = "#ff3b30";

/// 흰 잉크(ON/DIM/OUTLINE)를 다른 색으로. 초록·빨강·번개 같은 고정 색은 그대로
pub fn ink(svg: &str, (r, g, b): (u8, u8, u8)) -> String {
    svg.replace("255,255,255", &format!("{r},{g},{b}"))
}

fn svg(w: f64, h: f64, body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#)
}

/// 잉크, 투명도 a (0~1)
fn faint(a: f64) -> String {
    format!("rgba(255,255,255,{a:.3})")
}

/// Wi-Fi. level: 0~3 (켜진 막대 수), None = 꺼짐
pub fn wifi(level: Option<u8>) -> String {
    wifi_at(level.map_or(-1.0, |l| l as f32))
}

/// Wi-Fi, 막대 수의 사이 모습 (-1 = 꺼짐). 막대가 안쪽부터 차례로 켜진다
pub fn wifi_at(level: f32) -> String {
    let (cx, cy) = (10.0, 14.5);
    let lit = |n: u8| match (level as f64 - n as f64 + 1.0).clamp(0.0, 1.0) {
        1.0 => ON.to_string(),
        t => faint(0.3 + 0.7 * t),
    };
    let arc = |r: f64, color: String| {
        let d = r * std::f64::consts::FRAC_1_SQRT_2;
        format!(r#"<path d="M{} {} A{r} {r} 0 0 1 {} {}" fill="none" stroke="{color}" stroke-width="{STROKE}"/>"#, cx - d, cy - d, cx + d, cy - d)
    };
    let body = format!(r#"{}{}{}<circle cx="{cx}" cy="{}" r="1.7" fill="{}"/>"#, arc(4.4, lit(1)), arc(8.2, lit(2)), arc(12.0, lit(3)), cy - 0.3, lit(0));
    svg(20.0, 16.0, &body)
}

/// 배터리. percent 0~100 을 그대로 채움 폭으로 (둥근 안쪽 모양으로 잘라서 1% 도 자연스럽게)
/// 충전 중이면 초록 + 번개, 20% 이하면 빨강
pub fn battery(percent: u8, charging: bool) -> String {
    battery_at(percent as f32, Tone::of(percent, charging))
}

/// 배터리 채움의 색
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Low,
    Charging,
}

impl Tone {
    pub fn of(percent: u8, charging: bool) -> Self {
        match (charging, percent) {
            (true, _) => Tone::Charging,
            (_, ..=20) => Tone::Low,
            _ => Tone::Normal,
        }
    }
}

/// 배터리, 퍼센트의 사이 모습
pub fn battery_at(percent: f32, tone: Tone) -> String {
    let p = percent.clamp(0.0, 100.0) as f64;
    let charging = tone == Tone::Charging;
    let fill = match tone {
        Tone::Normal => ON,
        Tone::Low => RED,
        Tone::Charging => GREEN,
    };
    let (x, y, w, h) = (3.0, 4.5, 18.0, 8.0); // 채움 영역
    let bolt = if charging { bolt(x + w / 2.0, y + h / 2.0) } else { String::new() };
    let body = format!(
        r#"<defs><clipPath id="in"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2.2"/></clipPath></defs>
<rect x="1" y="2.5" width="22" height="12" rx="3.8" fill="none" stroke="{OUTLINE}" stroke-width="1.6"/>
<rect x="24.3" y="6.3" width="1.9" height="4.4" rx="0.95" fill="{OUTLINE}"/>
<rect x="{x}" y="{y}" width="{}" height="{h}" fill="{fill}" clip-path="url(#in)"/>{bolt}"#,
        if p > 0.0 { (w * p / 100.0).max(1.5) } else { 0.0 } // 1% 도 보이게
    );
    svg(27.0, 17.0, &body)
}

/// 번개: (cx, cy) 중심, 채움 영역 안에 쏙 들어가는 크기. 둥근 모서리 + 얇은 어두운 테두리로 배경과 분리
fn bolt(cx: f64, cy: f64) -> String {
    let pts = [(0.9, -3.9), (-2.6, 0.6), (-0.1, 0.6), (-0.9, 3.9), (2.6, -0.6), (0.1, -0.6)];
    let d: Vec<String> = pts.iter().map(|(x, y)| format!("{} {}", cx + x, cy + y)).collect();
    let d = format!("M{}Z", d.join(" L"));
    format!(
        r#"<path d="{d}" fill="none" stroke="rgba(0,0,0,0.35)" stroke-width="2"/><path d="{d}" fill="white" stroke="white" stroke-width="0.7"/>"#
    )
}

/// Bluetooth
pub fn bluetooth() -> String {
    svg(12.0, 16.0, &format!(r#"<path d="M2.2 4.9L9.6 11.1L6 14.2V1.8L9.6 4.9L2.2 11.1" fill="none" stroke="{ON}" stroke-width="2"/>"#))
}

/// 24×24 선 아이콘. 크기(두께)만 다르고 규칙은 모두 같다
fn line(width: f64, body: &str) -> String {
    svg(24.0, 24.0, &format!(r#"<g fill="none" stroke="{ON}" stroke-width="{width}">{body}</g>"#))
}

/// 소리. waves = 물결 수 0~2 와 그 사이 모습. 0 이면 ×
pub fn speaker(waves: f32) -> String {
    let part = |d: &str, a: f64| if a > 0.0 { format!(r#"<path d="{d}" stroke="{}"/>"#, faint(a)) } else { String::new() };
    let w = waves as f64;
    let body = [
        part("M15.5 9.5l5 5M20.5 9.5l-5 5", 1.0 - w.min(1.0)),
        part("M15 9.3a3.8 3.8 0 0 1 0 5.4", w.min(1.0)),
        part("M17.8 6.6a7.6 7.6 0 0 1 0 10.8", w - 1.0),
    ];
    line(2.0, &format!(r#"<path d="M4 9.8v4.4h3.2L11.5 18V6L7.2 9.8z" fill="{ON}"/>{}"#, body.concat()))
}

/// 소리 크기 → 물결 수
pub fn waves(percent: u8) -> f32 {
    match percent {
        0 => 0.0,
        1..=50 => 1.0,
        _ => 2.0,
    }
}

macro_rules! lines {
    ($($(#[$m:meta])* $name:ident = $width:literal, $body:literal;)*) => {
        $($(#[$m])* pub fn $name() -> String { line($width, $body) })*
    };
}

lines! {
    /// 어두운 모드
    moon = 2.0, r#"<path d="M19.5 14.2A8 8 0 1 1 9.8 4.5a6.3 6.3 0 0 0 9.7 9.7z"/>"#;
    /// 반투명 블러
    drop = 2.0, r#"<path d="M12 3.8c3.2 3.6 5.8 6.6 5.8 10a5.8 5.8 0 0 1-11.6 0c0-3.4 2.6-6.4 5.8-10z"/><path d="M12 16.6a2.8 2.8 0 0 0 2.8-2.8"/>"#;
    /// 밝기
    sun = 2.0, r#"<circle cx="12" cy="12" r="3.8"/><path d="M12 3v1.8M12 19.2V21M3 12h1.8M19.2 12H21M5.6 5.6l1.3 1.3M17.1 17.1l1.3 1.3M5.6 18.4l1.3-1.3M17.1 6.9l1.3-1.3"/>"#;
    /// 설정
    gear = 2.0, r#"<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"#;
    next = 2.4, r#"<path d="M9.5 6l6 6-6 6"/>"#;
    /// 들어가기 (로그인)
    enter = 2.2, r#"<path d="M5 12h13M12.5 6.5l5.5 5.5-5.5 5.5"/>"#;
    /// 다른 사람 고르기
    down = 2.4, r#"<path d="M6 9.5l6 6 6-6"/>"#;
    back = 2.3, r#"<path d="M14.5 6l-6 6 6 6"/>"#;
    check = 2.6, r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#;
    /// 비밀번호가 있는 네트워크
    lock = 2.0, r#"<rect x="5.5" y="11" width="13" height="9" rx="2.5"/><path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3"/>"#;
    headphones = 2.0, r#"<path d="M4.5 14v-2a7.5 7.5 0 0 1 15 0v2M4.5 14h2.2v5H6a1.5 1.5 0 0 1-1.5-1.5zM19.5 14h-2.2v5h.7a1.5 1.5 0 0 0 1.5-1.5z"/>"#;
    keyboard = 2.0, r#"<path d="M6 7h12a2.5 2.5 0 0 1 2.5 2.5v5A2.5 2.5 0 0 1 18 17H6a2.5 2.5 0 0 1-2.5-2.5v-5A2.5 2.5 0 0 1 6 7zM7.5 11h.01M11 11h.01M14.5 11h.01M9 14h6"/>"#;
    mouse = 2.0, r#"<path d="M12 3.5a5 5 0 0 1 5 5v7a5 5 0 0 1-10 0v-7a5 5 0 0 1 5-5zM12 7.5v2.5"/>"#;
}

/// 기다리는 동안 도는 고리. turn = 바퀴 (0..1)
pub fn ring(turn: f32) -> String {
    let arc = r#"<path d="M12 3.5a8.5 8.5 0 0 1 8.5 8.5"/>"#;
    line(2.6, &format!(r#"<circle cx="12" cy="12" r="8.5" stroke="{}"/><g transform="rotate({} 12 12)">{arc}</g>"#, faint(0.25), turn * 360.0))
}

/// 창 버튼 글리프 (닫기 ×, 최소화 −, 최대화 +, 창 모양 □). (cx, cy) 중심, s = 크기
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    Close,
    Minimize,
    Maximize,
    /// 윈도우 스타일 최대화 버튼 (둥근 사각형)
    Square,
}

pub fn glyph(g: Glyph, cx: f64, cy: f64, s: f64, color: &str) -> String {
    let h = s / 2.0;
    let line = |x1: f64, y1: f64, x2: f64, y2: f64| {
        format!(r#"<path d="M{} {} L{} {}" stroke="{color}" stroke-width="{GLYPH_STROKE}" fill="none"/>"#, cx + x1, cy + y1, cx + x2, cy + y2)
    };
    match g {
        Glyph::Close => line(-h, -h, h, h) + &line(-h, h, h, -h),
        Glyph::Minimize => line(-h, 0.0, h, 0.0),
        Glyph::Maximize => line(-h, 0.0, h, 0.0) + &line(0.0, -h, 0.0, h),
        Glyph::Square => format!(
            r#"<rect x="{}" y="{}" width="{s}" height="{s}" rx="{}" stroke="{color}" stroke-width="{GLYPH_STROKE}" fill="none"/>"#,
            cx - h,
            cy - h,
            s * 0.2
        ),
    }
}
