//! seonOS 공용 아이콘. 모든 아이콘은 같은 디자인 규칙을 따른다:
//!   - 선 끝·모서리 둥글게 (stroke-linecap/linejoin = round)
//!   - 선 두께는 STROKE 기준 (작은 글리프는 GLYPH_STROKE)
//!   - 꺼진/비활성 부분은 같은 색의 낮은 불투명도 (DIM)
//!   - 잉크는 흰색으로 그려지고, 밝은 모드에서는 `ink` 로 글자색으로 바꾼다
//! 상태(신호 세기, 잔량 ...)는 SVG 를 코드로 만들어서 반영한다.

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

/// Wi-Fi. level: 0~3 (켜진 막대 수), None = 꺼짐
pub fn wifi(level: Option<u8>) -> String {
    let (cx, cy) = (10.0, 14.5);
    let lit = |n: u8| if level.is_some_and(|l| l >= n) { ON } else { DIM };
    let arc = |r: f64, color: &str| {
        let d = r * 0.7071;
        format!(r#"<path d="M{} {} A{r} {r} 0 0 1 {} {}" fill="none" stroke="{color}" stroke-width="{STROKE}"/>"#, cx - d, cy - d, cx + d, cy - d)
    };
    let body = format!(r#"{}{}{}<circle cx="{cx}" cy="{}" r="1.7" fill="{}"/>"#, arc(4.4, lit(1)), arc(8.2, lit(2)), arc(12.0, lit(3)), cy - 0.3, lit(0));
    svg(20.0, 16.0, &body)
}

/// 배터리. percent 0~100 을 그대로 채움 폭으로 (둥근 안쪽 모양으로 잘라서 1% 도 자연스럽게)
/// 충전 중이면 초록 + 번개, 20% 이하면 빨강
pub fn battery(percent: u8, charging: bool) -> String {
    let p = percent.min(100) as f64;
    let fill = if charging { GREEN } else if p <= 20.0 { RED } else { ON };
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
