//! 설치 준비 완료, 그리고 디스크를 지우기 전에 한 번 더 묻는 창.

use iced::widget::{column, container, row, Space};
use iced::{Alignment, Border, Length, Shadow, Vector};
use seon_config::{ButtonSide, Mode};
use seon_theme::Rgba;
use seon_ui::{color, motion};

use super::disk::{kind, particle};
use super::TIMEZONE;
use crate::app::{Field, Page};
use crate::engine::{Disk, Kind, Part, Way, BOOT};
use crate::look::{body, say, tint, Shade, W};
use crate::parts::{at, bar, card, erase, fact, head, legend, line, link, page, size, swatch, wide, El};
use crate::{Message, Setup};

pub fn view(s: &Setup) -> El<'_> {
    let Some(d) = s.chosen() else { return head("설치 준비 완료", "") };
    let half = |name, parts: Vec<Part>| {
        let name = container(body(name).line_height(iced::Pixels(14.0)).quiet()).width(64);
        row![name, column![bar(parts.clone(), 14.0), legend(&parts)].spacing(8)].spacing(12)
    };
    let title = row![container(say(d.name.as_str(), 14.0, W::Semibold)).width(Length::Fill), body(kind(d)).quiet()].align_y(Alignment::Center);
    let disk = column![title, half("현재", d.parts.clone()), half("설치 후", after(d, s.way))].spacing(14);

    let look = format!("{} · {}", if s.config.mode == Mode::Light { "밝게" } else { "어둡게" }, s.config.wallpaper.name());
    let side = if s.config.buttons == ButtonSide::Left { "왼쪽" } else { "오른쪽" };
    let change = |page| Some(link("변경", Message::Fix(page)));
    let facts = column![
        fact("사용자", format!("{} ({})", s.field(Field::Name).trim(), s.field(Field::User)), 38.0, change(Page::Account)),
        line(),
        fact("컴퓨터 이름", s.field(Field::Host), 38.0, change(Page::Account)),
        line(),
        fact("테마", look, 38.0, change(Page::Look)),
        line(),
        fact("화면 및 창", format!("{}% · 창 버튼 {side}", (s.scale * 100.0).round()), 38.0, change(Page::Display)),
        line(),
        fact("인터넷", s.network.as_deref().unwrap_or("연결 안 됨"), 38.0, change(Page::Wifi)),
        line(),
        fact("시간대", TIMEZONE.1, 38.0, None),
    ];
    let content = column![card(disk, [14, 18]), card(facts, [2, 18])].spacing(10);
    page([head("설치 준비 완료", "설정을 확인한 다음 ‘설치’를 클릭하십시오."), at(130.0, 122.0, 600.0, content)])
}

/// 설치하고 나면 디스크가 어떻게 나뉘나
fn after(d: &Disk, way: Way) -> Vec<Part> {
    let part = |name: &str, bytes, kind| Part { name: name.into(), bytes, kind };
    if way == Way::Erase {
        return vec![part("시작 영역", BOOT, Kind::System), part("seonOS", d.bytes.saturating_sub(BOOT), Kind::SeonOs)];
    }
    // 가장 넓은 빈 공간에
    let room = d.parts.iter().filter(|p| p.kind == Kind::Free).map(|p| p.bytes).max();
    let mut used = false;
    let fill = |p: &Part| {
        if p.kind == Kind::Free && Some(p.bytes) == room && !std::mem::replace(&mut used, true) { part("seonOS", p.bytes, Kind::SeonOs) } else { p.clone() }
    };
    d.parts.iter().map(fill).collect()
}

/// 지우기 전에. 되돌릴 수 없는 일이라 여기서만 묻는다
pub fn sure(s: &Setup) -> El<'_> {
    let Some(d) = s.chosen() else { return Space::new().into() };
    let lost = d.parts.iter().filter(|p| p.kind != Kind::Free).map(|p| {
        let name = container(say(p.name.as_str(), 13.0, W::Semibold)).width(Length::Fill);
        row![swatch(p.kind), name, body(size(p.bytes)).hint()].spacing(8).align_y(Alignment::Center).height(32).into()
    });
    let warning = column![body("디스크의 모든 데이터가 삭제됩니다.").line_height(1.5).hint(), say("이 작업은 되돌릴 수 없습니다.", 13.0, W::Semibold).line_height(1.5).bad()].align_x(Alignment::Center);
    let content = column![
        say(format!("{}{} 지우겠습니까?", d.name, particle(&d.name, "을", "를")), 17.0, W::Bold),
        Space::new().height(16),
        container(column(lost)).padding([4, 14]).width(Length::Fill).style(|_| container::Style { background: Some(color(tint().card).into()), border: iced::border::rounded(14), ..Default::default() }),
        Space::new().height(14),
        warning,
        Space::new().height(20),
        row![wide("취소", Message::Cancel), erase("지우고 설치", Message::Erase)].spacing(8),
    ];
    container(content.align_x(Alignment::Center))
        .width(360)
        .padding(24)
        .style(|t| {
            let p = seon_ui::palette(t);
            let k = motion::opacity();
            // 창과 같은 표면이라 뒤를 흐리게 할 수 없다 → 창의 색 위에 재질을 덮은 색으로 막는다
            let base = p.surface_2.alpha(1.0);
            let fill = seon_ui::over(color(base), Rgba(p.material_strong.0, p.material_strong.1, p.material_strong.2, 0.78), 1.0);
            container::Style {
                background: Some(seon_ui::alpha(fill, k).into()),
                border: Border { radius: 24.0.into(), width: 1.0, color: seon_ui::alpha(seon_ui::edge(seon_theme::Rgba((fill.r * 255.0) as u8, (fill.g * 255.0) as u8, (fill.b * 255.0) as u8, 1.0), &p), k) },
                shadow: Shadow { color: color(p.shadow_float.color.faded(k)), offset: Vector::new(0.0, p.shadow_float.y), blur_radius: p.shadow_float.blur },
                ..Default::default()
            }
        })
        .into()
}

#[test]
fn after_installing() {
    use crate::engine::GB;
    let p = |bytes, kind| Part { name: String::new(), bytes: bytes * GB, kind };
    let d = Disk { id: String::new(), name: String::new(), bus: String::new(), bytes: 1000 * GB, parts: vec![p(598, Kind::Windows), p(1, Kind::Free), p(401, Kind::Free)], usable: true };
    let free: Vec<Kind> = after(&d, Way::Free).iter().map(|p| p.kind).collect();
    assert_eq!(free, [Kind::Windows, Kind::Free, Kind::SeonOs]);
    assert_eq!(after(&d, Way::Erase).iter().map(|p| p.bytes).sum::<u64>(), d.bytes);
}
