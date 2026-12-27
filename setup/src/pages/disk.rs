//! 설치할 디스크 선택. 고르기만 해서는 아무것도 바뀌지 않는다.

use iced::widget::{column, container, row, Space};
use iced::{border, Alignment, Border, Color, Length, Padding};
use seon_ui::{color, reveal, surface, Look};

use crate::engine::{Disk, Kind, Way};
use crate::look::{body, say, tint, Shade, W};
use crate::parts::{at, bar, choice, head, legend, page, scroll, size, El};
use crate::{Message, Setup};

pub fn view(s: &Setup) -> El<'_> {
    let disks = s.disks.iter().map(|d| if d.usable { disk(s, d) } else { fixed(d) });
    let list = container(scroll(column(disks).spacing(10))).max_height(406);
    let none = s.disks.is_empty() && s.looked;
    let list = column![].push(none.then(|| container(body("설치할 수 있는 디스크가 없습니다.").hint()).center_x(Length::Fill).padding([40, 0]))).push(list);
    page([head("설치할 디스크 선택", "‘설치’를 클릭하기 전에는 디스크가 변경되지 않습니다."), at(130.0, 122.0, 600.0, list)])
}

/// "NVMe · 1TB"
pub fn kind(d: &Disk) -> String {
    if d.bus.is_empty() { size(d.bytes) } else { format!("{} · {}", d.bus, size(d.bytes)) }
}

fn radio<'a>(on: bool) -> El<'a> {
    let dot = surface(Space::new().width(8).height(8), |p, s| Look::new(seon_ui::alpha(color(p.primary), s.on), color(p.primary)).radius(4.0)).selected(on);
    surface(dot, |p, s| Look::new(Color::TRANSPARENT, color(p.primary)).radius(9.0).outline(2.0, seon_ui::mix(color(p.on_surface_variant), color(p.primary), s.on))).selected(on).padding(5).into()
}

fn disk<'a>(s: &'a Setup, d: &'a Disk) -> El<'a> {
    let on = s.disk.as_ref() == Some(&d.id);
    let title = row![radio(on), say(d.name.as_str(), 14.0, W::Semibold), body(kind(d)).quiet()].spacing(10).align_y(Alignment::Center);
    let pick = surface(column![title, bar(d.parts.clone(), 12.0)].spacing(10), |p, _| Look::new(Color::TRANSPARENT, color(p.on_surface)))
        .on_press(Message::Disk(d.id.clone()))
        .padding(Padding { top: 14.0, ..Padding::ZERO })
        .width(Length::Fill);

    let way = if on { s.way } else { Way::Erase };
    let how = [(Way::Free, "빈 공간에 설치"), (Way::Erase, "디스크 지우고 설치")].map(|(w, name)| (name.to_string(), way == w, Message::Way(w)));
    let how = Setup::has_room(d).then(|| choice(how, 16.0));
    let loss = say(loss(s, d, way), 13.0, W::Semibold).line_height(1.5);
    let loss = if way == Way::Erase { loss.bad() } else { loss };
    let more = container(column![].push(how).push(loss).spacing(10)).padding(Padding { top: 10.0, ..Padding::ZERO });

    surface(column![pick, Space::new().height(10), legend(&d.parts), reveal(more, on)], |p, s| Look::new(color(tint().card), color(p.on_surface)).radius(16.0).outline(2.0, seon_ui::alpha(color(p.primary), s.on)))
        .selected(on)
        .padding(Padding { top: 0.0, bottom: 16.0, left: 18.0, right: 18.0 })
        .width(Length::Fill)
        .into()
}

/// 설치할 수 없는 것 (지금 켠 USB)
fn fixed(d: &Disk) -> El<'_> {
    let ring = container(Space::new()).width(18).height(18).style(|t| container::Style { border: Border { radius: 9.0.into(), width: 2.0, color: color(seon_ui::palette(t).separator) }, ..Default::default() });
    let line = row![ring, say(d.name.as_str(), 14.0, W::Semibold), container(body(kind(d))).width(Length::Fill), body("설치할 수 없음")].spacing(10).align_y(Alignment::Center);
    container(line)
        .padding([14, 18])
        .width(Length::Fill)
        .style(|t| container::Style {
            background: Some(color(tint().card).into()),
            border: border::rounded(16),
            text_color: Some(color(seon_ui::palette(t).on_surface_variant)),
            ..Default::default()
        })
        .into()
}

/// 받침이 있으면 앞의 것
pub fn particle(word: &str, with: &'static str, without: &'static str) -> &'static str {
    let last = word.trim_end_matches(['’', '\'', '"', ')']).chars().last().unwrap_or('가');
    let closed = match last {
        '가'..='힣' => !(last as u32 - '가' as u32).is_multiple_of(28),
        // 일, 삼, 육, 칠, 팔, 영
        '0' | '1' | '3' | '6' | '7' | '8' => true,
        _ => false,
    };
    if closed { with } else { without }
}

/// 이렇게 설치하면 있던 것이 어떻게 되나
fn loss(s: &Setup, d: &Disk, way: Way) -> String {
    let has = |k: Kind| d.parts.iter().any(|p| p.kind == k);
    match (way, has(Kind::Windows)) {
        (Way::Free, true) => "Windows와 파일은 유지됩니다. 컴퓨터를 켤 때 운영체제를 선택할 수 있습니다.".into(),
        (Way::Free, false) => "기존 파일은 유지됩니다.".into(),
        (Way::Erase, true) if d.parts.iter().filter(|p| p.kind == Kind::System).count() > 1 => "Windows와 모든 파일, 복구 영역이 삭제됩니다.".into(),
        (Way::Erase, true) => "Windows와 모든 파일이 삭제됩니다.".into(),
        (Way::Erase, false) => {
            let names: Vec<String> = d.parts.iter().filter(|p| p.kind == Kind::Data).map(|p| format!("‘{}’", p.name)).collect();
            let gone = if names.is_empty() { "디스크의 모든 데이터가 삭제됩니다.".into() } else { format!("{}의 모든 파일이 삭제됩니다.", names.join(", ")) };
            let mut others = s.disks.iter().filter(|o| o.usable && o.id != d.id);
            match (others.next(), others.next()) {
                (Some(o), None) => format!("{gone} {}{} 변경되지 않습니다.", o.name, particle(&o.name, "은", "는")),
                (Some(_), Some(_)) => format!("{gone} 다른 디스크는 변경되지 않습니다."),
                _ => gone,
            }
        }
    }
}

#[test]
fn particles() {
    assert_eq!(["내장 디스크 1", "내장 디스크 2", "내장 디스크 3", "자료", "사진"].map(|w| particle(w, "을", "를")), ["을", "를", "을", "를", "을"]);
}
