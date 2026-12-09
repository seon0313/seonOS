//! iOS 스타일 상태 아이콘: 둥근 끝, 살짝 두꺼운 선. SVG 를 코드로 만들어서 상태(신호 세기, 잔량)를 반영.

const ON: &str = "white";
const OFF: &str = "rgba(255,255,255,0.3)";

/// Wi-Fi. level: 0~3 (켜진 막대 수), None = 꺼짐
pub fn wifi(level: Option<u8>) -> String {
    let (cx, cy) = (10.0, 14.5);
    let lit = |n: u8| if level.is_some_and(|l| l >= n) { ON } else { OFF };
    let arc = |r: f64, color: &str| {
        let (dx, dy) = (r * 0.7071, r * 0.7071);
        format!(
            r#"<path d="M{} {} A{r} {r} 0 0 1 {} {}" fill="none" stroke="{color}" stroke-width="2.3" stroke-linecap="round"/>"#,
            cx - dx, cy - dy, cx + dx, cy - dy
        )
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 16">{}{}{}<circle cx="{cx}" cy="{}" r="1.7" fill="{}"/></svg>"#,
        arc(4.4, lit(1)),
        arc(8.2, lit(2)),
        arc(12.0, lit(3)),
        cy - 0.3,
        lit(0)
    )
}

/// 배터리. percent 0~100, 충전 중이면 초록 + 번개
pub fn battery(percent: u8, charging: bool) -> String {
    let fill = if charging { "#34c759" } else if percent <= 20 { "#ff3b30" } else { ON };
    let w = 18.0 * percent.min(100) as f64 / 100.0;
    let bolt = if charging { r#"<path d="M13 3.5 L9 9 H12.5 L11 13.5 L15 8 H11.5 Z" fill="white" stroke="rgba(0,0,0,0.5)" stroke-width="0.6"/>"# } else { "" };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 27 17">
<rect x="1" y="2.5" width="22" height="12" rx="3.8" fill="none" stroke="rgba(255,255,255,0.45)" stroke-width="1.6"/>
<rect x="24.3" y="6.3" width="1.9" height="4.4" rx="0.95" fill="rgba(255,255,255,0.45)"/>
<rect x="3" y="4.5" width="{w}" height="8" rx="2.2" fill="{fill}"/>{bolt}</svg>"#
    )
}
