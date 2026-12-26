//! 메뉴 (`.menu`): 반투명 재질 + 얇은 테두리 + 떠 있는 그림자, 항목은 호버 때 강조 배경.
//! 뒤 블러는 컴포지터가 그린다 (메뉴를 레이어 표면으로 띄울 때).

use iced::widget::{column, container, row, text, Space};
use iced::{border, Alignment, Border, Color, Element, Length, Shadow, Vector};

use crate::{alpha, color, mix, radius, surface};

pub const WIDTH: f32 = 220.0;

pub enum Entry<'a, M> {
    /// 이름, 단축키, 눌렀을 때 (None = 비활성)
    Item(&'a str, &'a str, Option<M>),
    Separator,
}

/// 창 안에 띄우는 메뉴 (그림자 포함)
pub fn menu<'a, M: Clone + 'a>(entries: Vec<Entry<'a, M>>) -> Element<'a, M> {
    build(entries, true)
}

/// 레이어 표면으로 띄우는 메뉴: 그림자·블러는 컴포지터가 그린다 (표면 크기 = `height`)
pub fn menu_surface<'a, M: Clone + 'a>(entries: Vec<Entry<'a, M>>) -> Element<'a, M> {
    build(entries, false)
}

/// 메뉴 전체 높이 (테두리·여백 포함)
pub fn height<M>(entries: &[Entry<'_, M>]) -> f32 {
    12.0 + entries.iter().map(|e| if matches!(e, Entry::Separator) { 11.0 } else { 30.0 }).sum::<f32>()
}

fn build<'a, M: Clone + 'a>(entries: Vec<Entry<'a, M>>, shadow: bool) -> Element<'a, M> {
    let items = entries.into_iter().map(|e| match e {
        Entry::Item(label, shortcut, msg) => item(label, shortcut, msg),
        Entry::Separator => container(separator()).padding([5, 8]).into(),
    });
    // 최소 폭 220 (CSS min-width)
    container(column(items).width(Length::Fixed(WIDTH - 12.0)))
        .padding(6)
        .style(move |t| {
            let p = crate::palette(t);
            let sh = p.shadow_float;
            container::Style {
                background: Some(color(p.material_strong).into()),
                border: Border { radius: radius::MD.into(), width: 1.0, color: crate::edge(p.material_strong, &p) },
                shadow: if shadow { Shadow { color: color(sh.color), offset: Vector::new(0.0, sh.y), blur_radius: sh.blur } } else { Shadow::default() },
                ..Default::default()
            }
        })
        .into()
}

fn item<'a, M: Clone + 'a>(label: &'a str, shortcut: &'a str, msg: Option<M>) -> Element<'a, M> {
    // 단축키는 이름보다 흐리게 (호버 때도 같은 비율로)
    let shortcut = text(shortcut).size(seon_theme::font::BODY).style(|t| text::Style { color: Some(color(crate::palette(t).on_surface_variant)) });
    let content: Element<'a, M> = row![text(label).size(seon_theme::font::BODY), Space::new().width(Length::Fill), shortcut]
        .spacing(24)
        .align_y(Alignment::Center)
        .into();
    surface(content, |p, s| {
        let fg = mix(color(p.on_surface), color(p.on_primary_container), s.hover);
        let bg = mix(Color::TRANSPARENT, color(p.primary_container), s.hover);
        let look = crate::Look::new(bg, fg).radius(radius::SM);
        if s.enabled > 0.5 { look } else { crate::Look { text: alpha(color(p.on_surface_variant), 0.5), ..look } }
    })
    .on_press_maybe(msg)
    .padding([0, 10])
    .height(30)
    .width(Length::Fill)
    .into()
}

/// 구분선: 얇은 선 (색은 테마를 따름)
fn separator<'a, M: 'a>() -> Element<'a, M> {
    container(Space::new().height(1).width(Length::Fill))
        .style(|t| container::Style { background: Some(color(crate::palette(t).hairline).into()), border: border::rounded(0), ..Default::default() })
        .into()
}
