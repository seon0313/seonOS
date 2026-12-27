//! 인터넷 연결. 없어도 넘어갈 수 있다.

use iced::widget::{column, container, row, Space};
use iced::{Alignment, Color, Length, Padding};
use seon_login::Secret;
use seon_theme::radius;
use seon_ui::{color, glyph, reveal, spinner, surface, unroll, Look};

use crate::engine::Network;
use crate::look::{say, touched, Shade, W};
use crate::parts::{at, card, head, line, page, scroll, well, El};
use crate::{Message, Setup};

pub fn view(s: &Setup) -> El<'_> {
    let mut lines = column![];
    for n in &s.networks {
        lines = lines.push(network(s, n)).push(line());
    }
    let hint = say("유선으로 연결하려면 LAN 케이블을 꽂으십시오.", 12.0, W::Normal).quiet();
    // 랜카드가 없거나 아직 찾는 중이면 비어 있고, 아파트라면 수십 개일 수도 있다
    let lines = container(scroll(container(lines).padding(Padding { top: 2.0, bottom: 1.0, left: 18.0, right: 18.0 }))).max_height(350);
    let list = column![].push((!s.networks.is_empty()).then(|| card(lines, 0))).push(container(hint).padding([0, 18])).spacing(12);
    page([head("인터넷 연결", "인터넷에 연결하지 않아도 설치할 수 있습니다."), at(210.0, 136.0, 440.0, list)])
}

fn network<'a>(s: &'a Setup, n: &'a Network) -> El<'a> {
    let on = s.network.as_ref() == Some(&n.name);
    let asking = s.asking.as_ref() == Some(&n.name);
    let name = say(n.name.as_str(), 13.0, if on { W::Semibold } else { W::Medium });
    let joined = row![say("연결됨", 12.0, W::Semibold), glyph(seon_icons::check(), 18.0, 18.0), Space::new().width(6)].spacing(6).align_y(Alignment::Center);
    let joined = container(joined).style(|t| container::Style { text_color: Some(color(seon_ui::palette(t).primary)), ..Default::default() });
    let lock = n.locked.then(|| container(glyph(seon_icons::lock(), 16.0, 16.0)).style(|t| container::Style { text_color: Some(color(seon_ui::palette(t).on_surface_variant)), ..Default::default() }));
    let signal = glyph(seon_icons::wifi(Some(n.level)), 20.0, 16.0);
    let line = row![signal, Space::new().width(12), container(name).width(Length::Fill), unroll(joined, on)].push(lock).align_y(Alignment::Center);
    let line = surface(line, |p, _| Look::new(Color::TRANSPARENT, color(p.on_surface))).on_press(Message::Pick(n.name.clone())).width(Length::Fill).height(50);
    column![line, reveal(password(s, asking), asking)].into()
}

/// 고른 네트워크 아래에 펼쳐지는 비밀번호 칸
fn password(s: &Setup, asking: bool) -> El<'_> {
    let busy = s.joining;
    let mut input = well(if asking { "key" } else { "" }, "비밀번호", if asking { s.key.reveal() } else { "" }, 36.0, s.key_wrong && asking).secure(true).on_submit(Message::Join);
    if asking && !busy {
        input = input.on_input(|v| Message::Key(Secret::new(v)));
    }
    let label: El = if busy { spinner(seon_icons::ring, 18.0) } else { say("연결", 13.0, W::Semibold).into() };
    let ready = asking && !s.key.is_empty();
    let join = surface(label, |p, s| {
        let k = 0.45 + 0.55 * s.enabled;
        Look::new(seon_ui::alpha(touched(color(p.primary), s.hover, s.press), k), seon_ui::alpha(color(p.on_primary), k)).radius(radius::SM)
    });
    let join = join.on_press_maybe(ready.then_some(Message::Join)).width(76).height(36).center_x();
    let wrong = if s.key_wrong && asking { "비밀번호가 올바르지 않습니다." } else { "" };
    let wrong = container(say(wrong, 12.0, W::Medium).bad()).height(18);
    container(column![row![input, join].spacing(8), wrong].spacing(6)).padding(Padding { left: 32.0, bottom: 14.0, ..Padding::ZERO }).into()
}
