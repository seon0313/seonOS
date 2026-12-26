//! 이 컴퓨터 정보. 전부 실제로 읽은 값이고, 알 수 없는 줄은 빼고 보여준다.

use std::fs::read_to_string;

use iced::widget::{column, container, rule, text, Space};
use iced::{border, font, Alignment, Element, Length, Padding};
use seon_config::Settings;
use seon_ui::{color, glyph, palette, radius};

use crate::Message;

pub fn view(_: &Settings) -> Element<'static, Message> {
    let logo = column![
        glyph(include_str!("../../assets/logo.svg").to_owned(), 112.0, 112.0),
        Space::new().height(14),
        text("seonOS").size(26).font(seon_theme::font::weight(font::Weight::Bold)).line_height(1.3),
        Space::new().height(2),
        quiet(concat!("버전 ", env!("CARGO_PKG_VERSION")).into()),
    ]
    .align_x(Alignment::Center);

    let facts = [
        ("컴퓨터 이름", computer_name()),
        ("프로세서", processor(&read_to_string("/proc/cpuinfo").unwrap_or_default())),
        // 컴포지터가 그림을 그리는 장치 이름을 알려준다
        ("그래픽", std::env::var("SEONOS_GPU").ok()),
        ("메모리", memory(&read_to_string("/proc/meminfo").unwrap_or_default())),
    ];
    let mut rows = column![];
    for (i, (name, value)) in facts.into_iter().filter_map(|(n, v)| Some((n, v.filter(|v| !v.is_empty())?))).enumerate() {
        if i > 0 {
            rows = rows.push(rule::horizontal(1).style(|t| rule::Style { color: color(palette(t).hairline), radius: 0.0.into(), fill_mode: rule::FillMode::Full, snap: true }));
        }
        let name = text(name).size(13).font(seon_theme::font::weight(font::Weight::Medium));
        let line = iced::widget::row![name, container(quiet(value)).align_right(Length::Fill)].spacing(12).align_y(Alignment::Center);
        rows = rows.push(container(line).center_y(44));
    }
    let card = container(rows)
        .padding([6, 16])
        .width(Length::Fill)
        .style(|t| container::Style { background: Some(color(palette(t).surface_2).into()), border: border::rounded(radius::LG), ..Default::default() });

    column![container(logo).center_x(Length::Fill).padding(Padding { top: 32.0, bottom: 4.0, ..Padding::ZERO }), card].spacing(20).into()
}

fn quiet(s: String) -> Element<'static, Message> {
    text(s).size(13).style(|t| text::Style { color: Some(color(palette(t).on_surface_variant)) }).into()
}

fn computer_name() -> Option<String> {
    Some(read_to_string("/proc/sys/kernel/hostname").ok()?.trim().to_owned())
}

/// "Intel(R) Core(TM) i7-1165G7 @ 2.80GHz". ARM 은 이름이 없는 경우가 많아서 구조와 코어 수로
fn processor(cpuinfo: &str) -> Option<String> {
    let field = |key: &str| cpuinfo.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_owned());
    let named = field("model name").or_else(|| field("Hardware"));
    named.or_else(|| {
        let cores = cpuinfo.lines().filter(|l| l.starts_with("processor")).count();
        let arch = if cfg!(target_arch = "aarch64") { "ARM 64비트" } else { std::env::consts::ARCH };
        (cores > 0).then(|| format!("{arch} · 코어 {cores}개"))
    })
}

/// 커널이 쓸 수 있는 메모리 (펌웨어가 가져간 만큼은 빠진다)
fn memory(meminfo: &str) -> Option<String> {
    let kb: f64 = meminfo.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.split_whitespace().next()?.parse().ok()?;
    Some(format!("{:.1}GB", kb / 1024.0 / 1024.0))
}

#[test]
fn facts() {
    assert_eq!(processor("processor\t: 0\nmodel name\t: Intel X\n").as_deref(), Some("Intel X"));
    assert!(processor("processor : 0\nprocessor : 1\nBogoMIPS : 48\n").unwrap().ends_with("코어 2개"));
    assert_eq!(processor(""), None);
    assert_eq!(memory("MemTotal:       16291652 kB\nMemFree: 1 kB").as_deref(), Some("15.5GB"));
}
