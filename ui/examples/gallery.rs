//! design/components.html 을 실제 부품으로 그린 것. 모양 비교·확인용.
//!   cargo run -p seon-ui --example gallery          (어두움)
//!   cargo run -p seon-ui --example gallery -- light (밝음)

use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{border, Alignment, Color, Element, Gradient, Length, Theme};
use seon_ui::{text as t, Entry, Kind, Mode};

#[derive(Debug, Clone)]
enum Msg {
    Side(bool),
    Switch(usize, bool),
    Chip(usize),
    Scale(usize),
    Search(String),
    Name(String),
    Slider(f32),
    Noop,
}

struct Gallery {
    mode: Mode,
    left: bool,
    switches: [bool; 3],
    chips: [bool; 2],
    scale: usize,
    search: String,
    name: String,
    slider: f32,
}

fn main() -> iced::Result {
    let mode = if std::env::args().any(|a| a == "light") { Mode::Light } else { Mode::Dark };
    let mut app = iced::application(
        move || Gallery { mode, left: true, switches: [true, false, true], chips: [true, false], scale: 1, search: String::new(), name: "seonOS".into(), slider: 0.4 },
        update,
        view,
    )
    .title("seon-ui")
    .theme(|g: &Gallery| seon_ui::theme(g.mode))
    .default_font(seon_theme::font::DEFAULT)
    .window_size((720.0, 1330.0));
    for f in seon_theme::font::FILES {
        app = app.font(*f);
    }
    app.run()
}

fn update(g: &mut Gallery, msg: Msg) {
    match msg {
        Msg::Side(l) => g.left = l,
        Msg::Switch(i, v) => g.switches[i] = v,
        Msg::Chip(i) => g.chips[i] = !g.chips[i],
        Msg::Scale(i) => g.scale = i,
        Msg::Search(s) => g.search = s,
        Msg::Name(s) => g.name = s,
        Msg::Slider(v) => g.slider = v,
        Msg::Noop => {}
    }
}

fn h3<'a>(s: &'a str) -> Element<'a, Msg> {
    container(t::label(s)).padding([22, 0]).padding(iced::Padding { top: 22.0, bottom: 10.0, ..Default::default() }).into()
}

fn view(g: &Gallery) -> Element<'_, Msg> {
    let p = g.mode.palette();
    let swatch = |c: seon_ui::Rgba, name: &'static str| -> Element<'_, Msg> {
        column![
            container(Space::new()).width(92).height(44).style(move |th: &Theme| container::Style {
                background: Some(Color::from(c).into()),
                border: iced::Border { radius: 10.0.into(), width: 1.0, color: seon_ui::color(seon_ui::palette(th).hairline) },
                ..Default::default()
            }),
            t::caption(name),
        ]
        .spacing(4)
        .into()
    };
    let colors = row![
        swatch(p.primary, "primary"),
        swatch(p.primary_container, "primary container"),
        swatch(p.secondary_container, "secondary container"),
        swatch(p.surface, "surface"),
        swatch(p.surface_2, "surface 2"),
        swatch(p.surface_4, "surface 4"),
    ]
    .spacing(10);

    let buttons = row![
        seon_ui::button("저장", Kind::Filled).on_press(Msg::Noop),
        seon_ui::button("미리보기", Kind::Tonal).on_press(Msg::Noop),
        seon_ui::button("취소", Kind::Outlined).on_press(Msg::Noop),
        seon_ui::button("더 알아보기", Kind::Text).on_press(Msg::Noop),
        seon_ui::button("비활성", Kind::Filled),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let selection = row![
        seon_ui::segmented([("왼쪽 (macOS)".to_string(), g.left, Msg::Side(true)), ("오른쪽 (Windows)".to_string(), !g.left, Msg::Side(false))]),
        seon_ui::switch(g.switches[0], |v| Msg::Switch(0, v)),
        seon_ui::switch(g.switches[1], |v| Msg::Switch(1, v)),
        seon_ui::chip("블러", g.chips[0], Msg::Chip(0)),
        seon_ui::chip("애니메이션", g.chips[1], Msg::Chip(1)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let inputs = row![
        seon_ui::field("검색", &g.search, Msg::Search).width(220),
        seon_ui::field("이름", &g.name, Msg::Name).width(220),
        seon_ui::slider(g.slider, Msg::Slider).width(220),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let scales = ["100%", "125%", "150%", "200%"].iter().enumerate().map(|(i, s)| (s.to_string(), g.scale == i, Msg::Scale(i)));
    let card = seon_ui::card([
        seon_ui::row("반투명 블러", Some("상단바·독·메뉴 뒤를 흐리게"), seon_ui::switch(g.switches[2], |v| Msg::Switch(2, v))),
        seon_ui::row("화면 배율", None, seon_ui::segmented(scales)),
    ]);

    let menu = seon_ui::menu(vec![
        Entry::Item("새 창", "⌘N", Some(Msg::Noop)),
        Entry::Item("열기…", "⌘O", Some(Msg::Noop)),
        Entry::Separator,
        Entry::Item("닫기", "⌘W", None),
    ]);
    let material = container(menu).width(Length::Fixed(220.0));
    let wallpaper = container(row![material, container(text("상단바 재질").font(seon_theme::font::weight(iced::font::Weight::Semibold))).padding([6, 14]).style(|th: &Theme| {
        let p = seon_ui::palette(th);
        container::Style { background: Some(Color::from(p.material).into()), border: iced::Border { radius: 999.0.into(), width: 1.0, color: Color::from(p.hairline) }, ..Default::default() }
    })].spacing(16))
    .padding(14)
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(
            Gradient::Linear(
                iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI * 0.75))
                    .add_stop(0.0, Color::from_rgb8(0x5b, 0x63, 0xc9))
                    .add_stop(0.6, Color::from_rgb8(0x2c, 0x8a, 0x95))
                    .add_stop(1.0, Color::from_rgb8(0x8a, 0x4d, 0x96)),
            )
            .into(),
        ),
        border: border::rounded(20),
        ..Default::default()
    });

    let radii = [("xs 6", 6.0), ("sm 10", 10.0), ("md 14", 14.0), ("lg 20", 20.0), ("xl 28", 28.0), ("full ∞", 999.0)].map(|(n, r)| -> Element<'_, Msg> {
        column![
            container(Space::new()).width(56).height(40).style(move |th: &Theme| container::Style {
                background: Some(seon_ui::color(seon_ui::palette(th).primary_container).into()),
                border: border::rounded(r),
                ..Default::default()
            }),
            container(t::caption(n)).center_x(56),
        ]
        .spacing(4)
        .into()
    });

    let type_scale = column![
        t::display("Display 34"),
        t::headline("Headline 22 — 설정"),
        t::title("Title 15 — 반투명 블러"),
        t::body("Body 13 — 상단바·독·런처 뒤를 흐리게 합니다."),
        t::caption("Caption 11 — 1초 안에 반영"),
    ]
    .spacing(4);

    let name = if g.mode == Mode::Dark { "어두운 테마" } else { "밝은 테마" };
    let page = column![
        t::headline(name),
        container(t::body("macOS 재질과 크기 · Material 3 색 체계와 모양").style(|th: &Theme| text::Style { color: Some(seon_ui::color(seon_ui::palette(th).on_surface_variant)) })).padding([4, 0]),
        h3("색 (시드: 인디고)"),
        colors,
        h3("버튼 — 알약 모양, 높이 32"),
        buttons,
        h3("선택 — 세그먼트 · 스위치 · 칩"),
        selection,
        h3("입력 · 슬라이더"),
        inputs,
        h3("목록 카드"),
        card,
        h3("반투명 재질 — 메뉴 (배경 위)"),
        wallpaper,
        h3("모서리"),
        row(radii).spacing(10),
        h3("글자"),
        type_scale,
    ];
    scrollable(container(page).padding(iced::Padding { top: 32.0, right: 40.0, bottom: 40.0, left: 40.0 })).into()
}
