//! 제어센터 그리기. 치수는 시트(제어센터) 그대로, 바뀌는 것은 모두 seon-ui 의 움직이는 부품으로.
//! 사라지는 중인 것까지 그려야 하므로 목록과 장치는 실제 상태가 아니라 `control.kept` 에서 읽는다.

use std::cell::Cell;
use std::rc::Rc;

use iced::widget::{column, container, row, scrollable, text, Column, Space, Text};
use iced::{border, font, Alignment, Color, Element, Length, Padding};
use seon_config::{Mode, Settings};
use seon_icons as icons;
use seon_theme::control::{CARD, GAP, PADDING};
use seon_ui::{
    alpha, button, cap, color, danger, field, gauge, glyph, mix, pages, palette, radius, reveal, rows, segmented_wide, slider, surface, swap, switch, touch, unroll, Kind, Look, Palette, Phase, Surface,
};

use super::{field_id, kept::{Kept, List}, App, Asking, Control, Message, Page};
use crate::plate::Plate;
use crate::system::{battery::Battery, bluetooth, wifi, wifi::Link, System};

type El<'a> = Element<'a, Message>;

/// 한 줄 높이 (목록)와 스크롤 없이 보이는 줄 수
const ROW: f32 = 44.0;
const ROWS: usize = 6;
/// 화면을 넘길 때 옆으로 움직이는 거리 (보이는 동안은 판의 여백을 넘지 않는다)
const SLIDE: f32 = 18.0;

pub fn view<'a>(control: &'a Control, system: &'a System, config: &'a Settings) -> El<'a> {
    let all = [main(&control.kept, system, config), wifi_page(control, system), bluetooth_page(control, system)];
    let current = match control.page {
        Page::Main => 0,
        Page::Wifi => 1,
        Page::Bluetooth => 2,
    };
    let content = pages(all.map(|p| p.padding(PADDING).width(Length::Fill).into()), current).slide(SLIDE);
    Plate { layer: super::LAYER, radius: seon_theme::control::RADIUS, content: content.into(), blur: config.blur }.into()
}

fn main<'a>(kept: &'a Kept, system: &'a System, config: &Settings) -> Column<'a, Message> {
    let wifi = Tile {
        // 꺼짐(-1) → 켜지며 막대가 차례로
        icon: gauge(system.wifi.as_ref().filter(|w| w.on).map_or(-1.0, |w| w.connected().map_or(3, |n| n.level) as f32), icons::wifi_at, 19.0, 15.2),
        name: "Wi-Fi",
        state: match &system.wifi {
            None => "장치 없음".into(),
            Some(w) if !w.on => "꺼짐".into(),
            Some(w) => match (w.connected(), w.networks.iter().any(|n| n.link == Link::Connecting)) {
                (Some(n), _) => n.name.clone(),
                (None, true) => "연결 중...".into(),
                (None, false) => "연결 안 됨".into(),
            },
        },
        on: system.wifi.as_ref().map(|w| w.on),
    };
    let bluetooth = Tile {
        icon: glyph(icons::bluetooth(), 13.0, 17.3),
        name: "Bluetooth",
        state: match &system.bluetooth {
            None => "장치 없음".into(),
            Some(b) if !b.on => "꺼짐".into(),
            Some(b) => {
                let linked: Vec<_> = b.devices.iter().filter(|d| d.connected).collect();
                match linked[..] {
                    [] => "연결 안 됨".into(),
                    [d] => d.name.clone(),
                    _ => format!("기기 {}개", linked.len()),
                }
            }
        },
        on: system.bluetooth.as_ref().map(|b| b.on),
    };
    let toggle = |icon, name, on| Tile { icon: glyph(icon, 18.0, 18.0), name, state: if on { "켜짐" } else { "꺼짐" }.into(), on: Some(on) };
    let tiles = column![
        row![wifi.with_page(Message::Wifi, Page::Wifi), bluetooth.with_page(Message::Bluetooth, Page::Bluetooth)].spacing(GAP),
        row![
            toggle(icons::moon(), "어두운 모드", config.mode == Mode::Dark).toggle(Message::Mode),
            toggle(icons::drop(), "반투명 블러", config.blur).toggle(Message::Blur),
        ]
        .spacing(GAP),
    ];
    column![tiles.spacing(GAP), levels(kept, system), below(battery_card(kept, system), GAP)]
}

// ---- 부품 ----

fn semibold<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Text<'a> {
    text(s).size(size).font(seon_theme::font::weight(font::Weight::Semibold)).wrapping(text::Wrapping::None)
}

/// 흐린 보조 글자
fn quiet<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Text<'a> {
    text(s).size(size).wrapping(text::Wrapping::None).style(|t| text::Style { color: Some(color(palette(t).on_surface_variant)) })
}

/// 위에 간격을 두고 (접히는 것은 간격까지 함께 접혀야 한다)
fn below<'a>(content: impl Into<El<'a>>, gap: f32) -> El<'a> {
    container(content).padding(Padding::ZERO.top(gap)).into()
}

/// 바뀌면 새 글자로 넘어가는 흐린 글자
fn quiet_swap<'a>(s: String, size: f32) -> El<'a> {
    swap(s, move |s| quiet(s.clone(), size).into()).into()
}

/// 안쪽 카드 (타일, 슬라이더, 배터리, 목록)
fn card<'a>(content: impl Into<El<'a>>, padding: impl Into<Padding>) -> El<'a> {
    container(content)
        .padding(padding)
        .width(Length::Fill)
        .style(|t| container::Style { background: Some(color(palette(t).hover).into()), border: border::rounded(CARD), ..Default::default() })
        .into()
}

/// 배경이 없다가 호버·누름 때만 보이는 버튼
fn plain<'a>(content: impl Into<El<'a>>, r: f32) -> Surface<'a, Message> {
    surface(content, move |p: &Palette, s: Phase| Look::new(touch(Color::TRANSPARENT, &s), color(p.on_surface)).radius(r))
}

/// 동그란 아이콘 버튼
fn round<'a>(icon: El<'a>, circle: f32) -> Surface<'a, Message> {
    plain(icon, radius::FULL).width(circle).height(circle).center_x()
}

/// 켜고 끄는 동그라미의 색: 꺼짐(회색) → 켜짐(강조)
fn circle(p: &Palette, s: &Phase) -> Look {
    let background = mix(color(p.surface_4), color(p.primary), s.on);
    Look::new(touch(background, s), mix(color(p.on_surface_variant), color(p.on_primary), s.on)).radius(radius::FULL)
}

const CIRCLE: f32 = 36.0;
const TILE: f32 = 60.0;

struct Tile<'a> {
    icon: El<'a>,
    name: &'static str,
    state: String,
    /// None = 이 컴퓨터에 없음
    on: Option<bool>,
}

impl<'a> Tile<'a> {
    fn labels(name: &'static str, state: String) -> El<'a> {
        let lines = column![semibold(name, 13.0).line_height(1.35), swap(state, |s| quiet(s.clone(), 11.0).line_height(1.35).into())].spacing(1);
        container(lines).width(Length::Fill).clip(true).into()
    }

    /// 전체가 버튼 하나
    fn toggle(self, msg: Message) -> El<'a> {
        let on = self.on == Some(true);
        let icon = surface(self.icon, |p: &Palette, s: Phase| circle(p, &s)).selected(on).width(CIRCLE).height(CIRCLE).center_x();
        let content: El = row![icon, Self::labels(self.name, self.state)].spacing(10).align_y(Alignment::Center).into();
        surface(content, |p: &Palette, s: Phase| Look::new(touch(color(p.hover), &s), color(p.on_surface)).radius(CARD))
            .on_press(msg)
            .padding([0, 12])
            .height(TILE)
            .width(Length::Fill)
            .into()
    }

    /// 동그라미는 켜고 끄기, 나머지는 목록 화면으로
    fn with_page(self, power: fn(bool) -> Message, page: Page) -> El<'a> {
        let on = self.on.unwrap_or(false);
        let missing = self.on.is_none();
        let icon = surface(self.icon, |p: &Palette, s: Phase| circle(p, &s))
            .selected(on)
            .on_press_maybe((!missing).then(|| power(!on)))
            .width(CIRCLE)
            .height(CIRCLE)
            .center_x();
        let next = container(dim(glyph(icons::next(), 14.0, 14.0), 0.55)).padding(Padding::ZERO.left(4));
        let open = row![Self::labels(self.name, self.state), unroll(next, !missing)].align_y(Alignment::Center);
        // 오른쪽 모서리만 둥글게 (카드 모양에 맞춰)
        let open = surface(open, |p: &Palette, s: Phase| {
            let mut look = Look::new(touch(Color::TRANSPARENT, &s), color(p.on_surface));
            look.border.radius = border::Radius::default().right(CARD);
            look
        })
        .on_press_maybe((!missing).then_some(Message::Page(page)))
        .padding(Padding { top: 0.0, right: 9.0, bottom: 0.0, left: 10.0 })
        .height(TILE)
        .width(Length::Fill);
        let tile = row![Space::new().width(12), icon, open].align_y(Alignment::Center);
        card(tile, 0)
    }
}

/// 내용을 옅게
fn dim<'a>(content: impl Into<El<'a>>, a: f32) -> El<'a> {
    container(content).style(move |t| container::Style { text_color: Some(alpha(color(palette(t).on_surface), a)), ..Default::default() }).into()
}

/// 밝기와 소리 (이 컴퓨터에 있는 것만)
fn levels<'a>(kept: &'a Kept, system: &'a System) -> El<'a> {
    let line = |left: El<'a>, value: f32, change: fn(f32) -> Message| row![left, slider(value, change).percent().width(Length::Fill)].spacing(8).height(38).align_y(Alignment::Center);
    let brightness = line(container(glyph(icons::sun(), 18.0, 18.0)).center_x(32).into(), kept.brightness.unwrap_or(0.0), Message::Brightness);
    let volume = kept.sound.filter(|s| !s.muted).map_or(0.0, |s| s.volume);
    let speaker = gauge(icons::waves((volume * 100.0).round() as u8), icons::speaker, 18.0, 18.0);
    let sound = line(round(speaker, 32.0).on_press(Message::Mute).into(), volume, Message::Volume);

    let rows = column![reveal(brightness, system.brightness.is_some()), reveal(sound, system.sound.is_some())];
    let card = card(rows, Padding { top: 8.0, right: 14.0, bottom: 8.0, left: 10.0 });
    reveal(below(card, GAP), system.brightness.is_some() || system.sound.is_some()).into()
}

/// 배터리 + 설정 버튼 + 전원 모드
fn battery_card<'a>(kept: &'a Kept, system: &'a System) -> El<'a> {
    let gear = surface(glyph(icons::gear(), 18.0, 18.0), |p: &Palette, s: Phase| Look::new(touch(color(p.hover), &s), color(p.on_surface)).radius(radius::FULL))
        .on_press(Message::Open(App::Settings))
        .width(CIRCLE)
        .height(CIRCLE)
        .center_x();
    let battery = kept.battery.as_ref().map(battery_line).unwrap_or(Space::new().into());
    // 배터리가 없는 컴퓨터
    let title = swap(system.power.is_some(), |modes| semibold(if *modes { "전원 모드" } else { "설정" }, 15.0).into());
    let line = |e: El<'a>| container(e).center_y(CIRCLE).width(Length::Fill).into();
    let top = pages([line(battery), line(title.into())], if system.battery.is_some() { 0 } else { 1 });
    let top = row![top, gear].spacing(10).align_y(Alignment::Center).padding(Padding::ZERO.left(4));

    let modes = kept.power.iter().flat_map(|p| p.modes.iter().map(|&m| (m.name().to_string(), p.active == Some(m), Message::Power(m))));
    let modes = reveal(below(segmented_wide(modes), 10.0), system.power.is_some());
    card(column![top, modes], Padding { top: 10.0, right: 12.0, bottom: 12.0, left: 12.0 })
}

fn battery_line(b: &Battery) -> El<'_> {
    let percent = b.percent;
    let icon = swap(icons::Tone::of(percent, b.charging()), move |&tone| gauge(percent as f32, move |p| icons::battery_at(p, tone), 32.0, 20.1));
    let number = swap(percent, |p| semibold(format!("{p}%"), 15.0).into());
    row![icon, number, quiet_swap(b.label(), 12.0)].spacing(10).align_y(Alignment::Center).into()
}

// ---- 목록 화면 ----

fn header<'a>(title: &'static str, on: bool, power: fn(bool) -> Message) -> El<'a> {
    row![
        round(glyph(icons::back(), 18.0, 18.0), 32.0).on_press(Message::Page(Page::Main)),
        semibold(title, 15.0),
        Space::new().width(Length::Fill),
        switch(on, power)
    ]
    .spacing(8)
    .height(36)
    .padding(Padding::ZERO.right(6))
    .align_y(Alignment::Center)
    .into()
}

/// 목록 카드: 줄들, 또는 목록이 없을 때의 한마디
fn body<'a>(list: List, off: &'static str, empty: &'static str, lines: Vec<rows::Row<'a, Message>>, asking: bool) -> El<'a> {
    let message = swap(list == List::Off, move |is_off| quiet(if *is_off { off } else { empty }, 13.0).into()).center();
    let message = container(message).center_x(Length::Fill).center_y(88);

    // 여섯 줄까지만 보이고 스크롤. 다 보일 때는 반올림 차이로 스크롤이 생기지 않게 조금 넉넉히
    let count = lines.iter().filter(|l| l.shown).count();
    let max = ROW * ROWS as f32 + if asking { ASK } else { 0.0 } + if count <= ROWS { 0.5 } else { 0.0 };
    // 막대는 커서가 목록 위에 있을 때만
    let hover = Rc::new(Cell::new(0.0));
    let over = hover.clone();
    let bar = scrollable::Scrollbar::new().width(4).scroller_width(4).margin(0);
    let lines = scrollable(rows::rows(lines)).direction(scrollable::Direction::Vertical(bar)).width(Length::Fill).style(move |t, status| {
        let mut style = scrollable::default(t, status);
        style.vertical_rail.background = None;
        style.vertical_rail.border = border::rounded(2);
        style.vertical_rail.scroller.background = alpha(color(palette(t).on_surface_variant), 0.5 * over.get()).into();
        style.vertical_rail.scroller.border = border::rounded(2);
        style
    });
    card(pages([message.into(), cap(lines, max).hover(hover).into()], if list == List::Rows { 1 } else { 0 }), 6)
}

/// 목록 한 줄: 아이콘, 이름, 오른쪽 설명, (자물쇠), (체크)
fn item<'a>(icon: El<'a>, name: &str, note: &'static str, locked: bool, on: bool, msg: Option<Message>) -> El<'a> {
    let name = swap((name.to_owned(), on), |(name, on)| {
        if *on { semibold(name.clone(), 13.0).into() } else { text(name.clone()).size(13).wrapping(text::Wrapping::None).into() }
    });
    let note = swap(note, |note| quiet(*note, 12.0).into()).end();
    let mut line = row![icon, container(name).width(Length::Fill).clip(true), note].spacing(12).align_y(Alignment::Center);
    if locked {
        line = line.push(dim(glyph(icons::lock(), 14.0, 14.0), 0.6));
    }
    let check = container(glyph(icons::check(), 16.0, 16.0))
        .padding(Padding::ZERO.left(12))
        .style(|t| container::Style { text_color: Some(color(palette(t).primary)), ..Default::default() });
    let line = row![line, unroll(check, on)].align_y(Alignment::Center);
    plain(line, 8.0).on_press_maybe(msg).padding([0, 10]).height(ROW).width(Length::Fill).into()
}

/// 맨 아래 "… 설정" 버튼
fn footer<'a>(label: &'static str, app: App) -> El<'a> {
    let label = text(label).size(13).font(seon_theme::font::weight(font::Weight::Medium));
    surface(label, |p: &Palette, s: Phase| Look::new(touch(Color::TRANSPARENT, &s), color(p.primary)).radius(radius::FULL))
        .on_press(Message::Open(app))
        .padding([0, 16])
        .height(36)
        .width(Length::Fill)
        .into()
}

fn wifi_page<'a>(control: &'a Control, system: &'a System) -> Column<'a, Message> {
    let kept = &control.kept;
    let wifi = system.wifi.as_ref();
    let lines = kept.networks.iter().map(|(n, shown)| {
        let failed = wifi.is_some_and(|w| w.failed.as_ref() == Some(&n.name));
        let note = match n.link {
            Link::Connected => "연결됨",
            Link::Connecting => "연결 중...",
            Link::None if failed => "연결 안 됨",
            Link::None => "",
        };
        let icon = gauge(n.level as f32, icons::wifi_at, 18.0, 14.4);
        let line = item(icon, &n.name, note, n.security.locked(), n.link == Link::Connected, Some(Message::Network(n.name.clone())));
        // 비밀번호 칸은 줄마다 접힌 채로 있다가 펴진다
        let open = control.asking.as_ref().is_some_and(|a| a.network == n.name);
        let field = kept.asked.iter().find(|a| a.network == n.name).map(|a| ask(a, n)).unwrap_or(Space::new().into());
        rows::Row { key: n.name.clone(), shown, content: column![line, reveal(field, open)].into() }
    });
    let body = body(kept.wifi, "Wi-Fi가 꺼져 있습니다.", "네트워크 검색 중...", lines.collect(), control.asking.is_some());
    column![header("Wi-Fi", wifi.is_some_and(|w| w.on), Message::Wifi), body].push(control.wifi_app.then(|| footer("Wi-Fi 설정…", App::Wifi))).spacing(GAP)
}

/// 비밀번호 칸이 차지하는 높이
const ASK: f32 = 70.0;

/// 누른 네트워크 아래에 펼쳐지는 비밀번호 칸
fn ask<'a>(a: &'a Asking, n: &wifi::Network) -> El<'a> {
    let enough = a.password.0.chars().count() >= n.security.min_password();
    let input = field("비밀번호", &a.password.0, |s| Message::Password(wifi::Secret(s))).id(field_id()).secure(true).on_submit(Message::Join).width(Length::Fill);
    let join = button("연결", Kind::Filled).on_press_maybe(enough.then_some(Message::Join));
    let hint = if a.wrong {
        "연결할 수 없습니다. 비밀번호를 확인하십시오."
    } else if n.security == wifi::Security::Psk {
        "8자 이상"
    } else {
        ""
    };
    let hint = swap((hint, a.wrong), |(hint, wrong)| if *wrong { text(*hint).size(11).style(|_| text::Style { color: Some(danger()) }).into() } else { quiet(*hint, 11.0).into() });
    let content = column![row![input, join].spacing(8).align_y(Alignment::Center), container(hint).padding([0, 4])].spacing(4);
    container(content).padding(Padding { top: 2.0, right: 10.0, bottom: 0.0, left: 10.0 }).height(ASK).into()
}

fn bluetooth_page<'a>(control: &'a Control, system: &'a System) -> Column<'a, Message> {
    let kept = &control.kept;
    let lines = kept.devices.iter().map(|(d, shown)| {
        let icon = match d.kind {
            bluetooth::Kind::Headphones => glyph(icons::headphones(), 18.0, 18.0),
            bluetooth::Kind::Keyboard => glyph(icons::keyboard(), 18.0, 18.0),
            bluetooth::Kind::Mouse => glyph(icons::mouse(), 18.0, 18.0),
            bluetooth::Kind::Other => container(glyph(icons::bluetooth(), 12.0, 16.0)).center_x(18).into(),
        };
        let note = match (d.busy, d.connected, d.failed) {
            (true, false, _) => "연결 중...",
            (true, true, _) => "연결 해제 중...",
            (_, true, _) => "연결됨",
            (_, _, true) => "연결 실패",
            _ => "연결 안 됨",
        };
        let press = (!d.busy).then(|| Message::Device(d.path.clone(), !d.connected));
        rows::Row { key: d.path.to_string(), shown, content: item(icon, &d.name, note, false, d.connected, press) }
    });
    let body = body(kept.bluetooth, "Bluetooth가 꺼져 있습니다.", "페어링된 기기가 없습니다.", lines.collect(), false);
    column![header("Bluetooth", system.bluetooth.as_ref().is_some_and(|b| b.on), Message::Bluetooth), body]
        .push(control.bluetooth_app.then(|| footer("Bluetooth 설정…", App::Bluetooth)))
        .spacing(GAP)
}
