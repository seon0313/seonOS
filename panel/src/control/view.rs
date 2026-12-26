//! 제어센터 그리기. 치수는 시트(제어센터) 그대로.

use iced::widget::{column, container, row, scrollable, text, Column, Space, Text};
use iced::{border, font, Alignment, Color, Element, Length, Padding};
use seon_config::{Mode, Settings};
use seon_icons as icons;
use seon_theme::control::{CARD, GAP, PADDING};
use seon_ui::{alpha, button, color, field, glyph, mix, palette, radius, segmented_wide, slider, surface, switch, touch, Kind, Look, Palette, Phase, Surface};

use super::{field_id, plate::Plate, App, Asking, Control, Message, Page};
use crate::system::{battery::Battery, bluetooth, levels::Sound, power::Power, wifi, wifi::Link, System};

type El<'a> = Element<'a, Message>;

/// 한 줄 높이 (목록)와 스크롤 없이 보이는 줄 수
const ROW: f32 = 44.0;
const ROWS: usize = 6;

pub fn view<'a>(control: &'a Control, system: &'a System, config: &'a Settings) -> El<'a> {
    let page = match control.page {
        Page::Main => main(system, config),
        Page::Wifi => wifi_page(control, system),
        Page::Bluetooth => bluetooth_page(control, system),
    };
    Plate { content: page.spacing(GAP).padding(PADDING).width(Length::Fill).into(), blur: config.blur }.into()
}

fn main<'a>(system: &'a System, config: &Settings) -> Column<'a, Message> {
    let wifi = Tile {
        icon: icons::wifi(system.wifi.as_ref().filter(|w| w.on).map(|w| w.connected().map_or(3, |n| n.level))),
        size: (19.0, 15.2),
        name: "Wi-Fi",
        state: match &system.wifi {
            None => "장치 없음".into(),
            Some(w) if !w.on => "꺼짐".into(),
            Some(w) => match (w.connected(), w.networks.iter().any(|n| n.link == Link::Connecting)) {
                (Some(n), _) => n.name.clone(),
                (None, true) => "연결 중…".into(),
                (None, false) => "연결 안 됨".into(),
            },
        },
        on: system.wifi.as_ref().map(|w| w.on),
    };
    let bluetooth = Tile {
        icon: icons::bluetooth(),
        size: (13.0, 17.3),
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
    let toggle = |icon, name, on| Tile { icon, size: (18.0, 18.0), name, state: if on { "켜짐" } else { "꺼짐" }.into(), on: Some(on) };
    let mut page = column![
        row![wifi.with_page(Message::Wifi, Page::Wifi), bluetooth.with_page(Message::Bluetooth, Page::Bluetooth)].spacing(GAP),
        row![
            toggle(icons::moon(), "어두운 모드", config.mode == Mode::Dark).toggle(Message::Mode),
            toggle(icons::drop(), "반투명 블러", config.blur).toggle(Message::Blur),
        ]
        .spacing(GAP),
    ];
    if system.brightness.is_some() || system.sound.is_some() {
        page = page.push(levels(system.brightness, system.sound));
    }
    page.push(battery_card(system.battery.as_ref(), system.power.as_ref()))
}

// ---- 부품 ----

fn semibold<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Text<'a> {
    text(s).size(size).font(seon_theme::font::weight(font::Weight::Semibold)).wrapping(text::Wrapping::None)
}

/// 흐린 보조 글자
fn quiet<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Text<'a> {
    text(s).size(size).wrapping(text::Wrapping::None).style(|t| text::Style { color: Some(color(palette(t).on_surface_variant)) })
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
fn round<'a>(icon: String, size: f32, circle: f32) -> Surface<'a, Message> {
    plain(glyph(icon, size, size), radius::FULL).width(circle).height(circle).center_x()
}

/// 켜고 끄는 동그라미의 색: 꺼짐(회색) → 켜짐(강조)
fn circle(p: &Palette, s: &Phase) -> Look {
    let background = mix(color(p.surface_4), color(p.primary), s.on);
    Look::new(touch(background, s), mix(color(p.on_surface_variant), color(p.on_primary), s.on)).radius(radius::FULL)
}

const CIRCLE: f32 = 36.0;
const TILE: f32 = 60.0;

struct Tile {
    icon: String,
    size: (f32, f32),
    name: &'static str,
    state: String,
    /// None = 이 컴퓨터에 없음
    on: Option<bool>,
}

impl Tile {
    fn labels<'a>(name: &'static str, state: String) -> El<'a> {
        let lines = column![semibold(name, 13.0).line_height(1.35), quiet(state, 11.0).line_height(1.35)].spacing(1);
        container(lines).width(Length::Fill).clip(true).into()
    }

    /// 전체가 버튼 하나
    fn toggle<'a>(self, msg: Message) -> El<'a> {
        let on = self.on == Some(true);
        let icon = surface(glyph(self.icon, self.size.0, self.size.1), |p: &Palette, s: Phase| circle(p, &s)).selected(on).width(CIRCLE).height(CIRCLE).center_x();
        let content: El = row![icon, Self::labels(self.name, self.state)].spacing(10).align_y(Alignment::Center).into();
        surface(content, |p: &Palette, s: Phase| Look::new(touch(color(p.hover), &s), color(p.on_surface)).radius(CARD))
            .on_press(msg)
            .padding([0, 12])
            .height(TILE)
            .width(Length::Fill)
            .into()
    }

    /// 동그라미는 켜고 끄기, 나머지는 목록 화면으로
    fn with_page<'a>(self, power: fn(bool) -> Message, page: Page) -> El<'a> {
        let on = self.on.unwrap_or(false);
        let missing = self.on.is_none();
        let icon = surface(glyph(self.icon, self.size.0, self.size.1), |p: &Palette, s: Phase| circle(p, &s))
            .selected(on)
            .on_press_maybe((!missing).then(|| power(!on)))
            .width(CIRCLE)
            .height(CIRCLE)
            .center_x();
        let mut open = row![Self::labels(self.name, self.state)].spacing(4).align_y(Alignment::Center);
        if !missing {
            open = open.push(dim(glyph(icons::next(), 14.0, 14.0), 0.55));
        }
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
fn levels<'a>(brightness: Option<f32>, sound: Option<Sound>) -> El<'a> {
    let line = |left: El<'a>, value: f32, change: fn(f32) -> Message| -> El<'a> {
        let percent = text(format!("{}%", percent(value)))
            .size(12)
            .font(seon_theme::font::weight(font::Weight::Medium))
            .width(40)
            .align_x(Alignment::End)
            .style(|t| text::Style { color: Some(color(palette(t).on_surface_variant)) });
        row![left, slider(value, change).width(Length::Fill), percent].spacing(8).height(38).align_y(Alignment::Center).into()
    };
    let mut rows = column![];
    if let Some(v) = brightness {
        rows = rows.push(line(container(glyph(icons::sun(), 18.0, 18.0)).center_x(32).into(), v, Message::Brightness));
    }
    if let Some(s) = sound {
        let volume = if s.muted { 0.0 } else { s.volume };
        rows = rows.push(line(round(icons::speaker(percent(volume)), 18.0, 32.0).on_press(Message::Mute).into(), volume, Message::Volume));
    }
    card(rows, Padding { top: 8.0, right: 14.0, bottom: 8.0, left: 10.0 })
}

fn percent(v: f32) -> u8 {
    (v * 100.0).round() as u8
}

/// 배터리 + 설정 버튼 + 전원 모드
fn battery_card<'a>(battery: Option<&Battery>, power: Option<&Power>) -> El<'a> {
    let gear = surface(glyph(icons::gear(), 18.0, 18.0), |p: &Palette, s: Phase| Look::new(touch(color(p.hover), &s), color(p.on_surface)).radius(radius::FULL))
        .on_press(Message::Open(App::Settings))
        .width(CIRCLE)
        .height(CIRCLE)
        .center_x();
    let mut top = row![].spacing(10).align_y(Alignment::Center).padding(Padding::ZERO.left(4));
    top = match battery {
        Some(b) => top.push(glyph(icons::battery(b.percent, b.charging()), 32.0, 20.1)).push(semibold(format!("{}%", b.percent), 15.0)).push(quiet(b.label(), 12.0)),
        // 배터리가 없는 컴퓨터
        None => top.push(semibold(if power.is_some() { "전원 모드" } else { "설정" }, 15.0)),
    };
    let mut rows = column![top.push(Space::new().width(Length::Fill)).push(gear)].spacing(10);
    if let Some(p) = power {
        rows = rows.push(segmented_wide(p.modes.iter().map(|&m| (m.name().to_string(), p.active == Some(m), Message::Power(m)))));
    }
    card(rows, Padding { top: 10.0, right: 12.0, bottom: 12.0, left: 12.0 })
}

// ---- 목록 화면 ----

fn header<'a>(title: &'static str, on: bool, power: fn(bool) -> Message) -> El<'a> {
    row![
        round(icons::back(), 18.0, 32.0).on_press(Message::Page(Page::Main)),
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

/// 목록이 비었을 때
fn message<'a>(s: &'static str) -> El<'a> {
    card(container(quiet(s, 13.0)).center_x(Length::Fill).center_y(88), 6)
}

/// 줄이 많으면 여섯 줄까지만 보이고 스크롤
fn list<'a>(rows: Vec<El<'a>>, open: bool) -> El<'a> {
    let long = rows.len() > ROWS;
    let rows = column(rows).width(Length::Fill);
    if !long {
        return card(rows, 6);
    }
    let bar = scrollable::Scrollbar::new().width(4).scroller_width(4).margin(0);
    let height = ROW * ROWS as f32 + if open { ASK } else { 0.0 };
    let list = scrollable(rows).direction(scrollable::Direction::Vertical(bar)).height(height).style(|t, status| {
        let shown = if matches!(status, scrollable::Status::Active { .. }) { 0.0 } else { 0.5 };
        let mut style = scrollable::default(t, status);
        style.vertical_rail.background = None;
        style.vertical_rail.border = border::rounded(2);
        style.vertical_rail.scroller.background = alpha(color(palette(t).on_surface_variant), shown).into();
        style.vertical_rail.scroller.border = border::rounded(2);
        style
    });
    card(list, 6)
}

/// 목록 한 줄: 아이콘, 이름, 오른쪽 설명, (자물쇠), (체크)
fn item<'a>(icon: El<'a>, name: &str, note: &'static str, locked: bool, on: bool, msg: Option<Message>) -> El<'a> {
    let name = if on { semibold(name.to_owned(), 13.0) } else { text(name.to_owned()).size(13).wrapping(text::Wrapping::None) };
    let mut line = row![icon, container(name).width(Length::Fill).clip(true), quiet(note, 12.0)].spacing(12).align_y(Alignment::Center);
    if locked {
        line = line.push(dim(glyph(icons::lock(), 14.0, 14.0), 0.6));
    }
    if on {
        let check = container(glyph(icons::check(), 16.0, 16.0)).style(|t| container::Style { text_color: Some(color(palette(t).primary)), ..Default::default() });
        line = line.push(check);
    }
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
    let wifi = system.wifi.as_ref();
    let on = wifi.is_some_and(|w| w.on);
    let body = match wifi {
        Some(w) if w.on && !w.networks.is_empty() => {
            let asking = control.asking.as_ref();
            let rows = w.networks.iter().map(|n| {
                let failed = w.failed.as_ref() == Some(&n.name);
                let note = match n.link {
                    Link::Connected => "연결됨",
                    Link::Connecting => "연결 중…",
                    Link::None if failed => "연결 안 됨",
                    Link::None => "",
                };
                let icon = glyph(icons::wifi(Some(n.level)), 18.0, 14.4);
                let line = item(icon, &n.name, note, n.security.locked(), n.link == Link::Connected, Some(Message::Network(n.name.clone())));
                match asking.filter(|a| a.network == n.name) {
                    Some(a) => column![line, ask(a, n)].into(),
                    None => line,
                }
            });
            list(rows.collect(), asking.is_some())
        }
        Some(w) if w.on => message("주변 네트워크를 찾는 중이에요"),
        _ => message("Wi-Fi가 꺼져 있어요"),
    };
    column![header("Wi-Fi", on, Message::Wifi), body].push(control.wifi_app.then(|| footer("Wi-Fi 설정…", App::Wifi)))
}

/// 비밀번호 칸이 차지하는 높이
const ASK: f32 = 70.0;

/// 누른 네트워크 아래에 펼쳐지는 비밀번호 칸
fn ask<'a>(a: &'a Asking, n: &wifi::Network) -> El<'a> {
    let enough = a.password.0.chars().count() >= n.security.min_password();
    let input = field("비밀번호", &a.password.0, |s| Message::Password(wifi::Secret(s))).id(field_id()).secure(true).on_submit(Message::Join).width(Length::Fill);
    let join = button("연결", Kind::Filled).on_press_maybe(enough.then_some(Message::Join));
    let hint = if a.wrong {
        text("연결하지 못했어요. 비밀번호를 확인해 주세요").style(|t: &iced::Theme| text::Style { color: Some(t.palette().danger) })
    } else if n.security == wifi::Security::Psk {
        quiet("8자 이상", 11.0)
    } else {
        quiet("", 11.0)
    };
    let content = column![row![input, join].spacing(8).align_y(Alignment::Center), container(hint.size(11)).padding([0, 4])].spacing(4);
    container(content).padding(Padding { top: 2.0, right: 10.0, bottom: 0.0, left: 10.0 }).height(ASK).into()
}

fn bluetooth_page<'a>(control: &Control, system: &'a System) -> Column<'a, Message> {
    let bt = system.bluetooth.as_ref();
    let body = match bt {
        Some(b) if b.on && !b.devices.is_empty() => {
            let rows = b.devices.iter().map(|d| {
                let icon = match d.kind {
                    bluetooth::Kind::Headphones => glyph(icons::headphones(), 18.0, 18.0),
                    bluetooth::Kind::Keyboard => glyph(icons::keyboard(), 18.0, 18.0),
                    bluetooth::Kind::Mouse => glyph(icons::mouse(), 18.0, 18.0),
                    bluetooth::Kind::Other => container(glyph(icons::bluetooth(), 12.0, 16.0)).center_x(18).into(),
                };
                let note = match (d.busy, d.connected, d.failed) {
                    (true, false, _) => "연결 중…",
                    (true, true, _) => "끊는 중…",
                    (_, true, _) => "연결됨",
                    (_, _, true) => "연결하지 못함",
                    _ => "연결 안 됨",
                };
                item(icon, &d.name, note, false, d.connected, (!d.busy).then(|| Message::Device(d.path.clone(), !d.connected)))
            });
            list(rows.collect(), false)
        }
        Some(b) if b.on => message("페어링된 기기가 없어요"),
        _ => message("Bluetooth가 꺼져 있어요"),
    };
    column![header("Bluetooth", bt.is_some_and(|b| b.on), Message::Bluetooth), body]
        .push(control.bluetooth_app.then(|| footer("Bluetooth 설정…", App::Bluetooth)))
}
