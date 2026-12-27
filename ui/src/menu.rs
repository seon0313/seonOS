//! 메뉴 (`.menu`): 반투명 재질 + 얇은 테두리 + 떠 있는 그림자, 항목은 호버 때 강조 배경.
//! 뒤 블러는 컴포지터가 그린다 (메뉴를 레이어 표면으로 띄울 때).

use iced::widget::{column, container, mouse_area, row, text, Space};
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
    build(entries, true, None)
}

/// 레이어 표면으로 띄우는 메뉴: 그림자·블러는 컴포지터가 그린다 (표면 크기 = `height`).
/// `picked` = 고른 항목 (몇 번째 줄). 마우스가 옮기거나 메뉴를 벗어나면 `on_pick` 을 보낸다
pub fn menu_surface<'a, M: Clone + 'a>(entries: Vec<Entry<'a, M>>, picked: Option<usize>, on_pick: impl Fn(Option<usize>) -> M) -> Element<'a, M> {
    let leave = on_pick(None);
    let pick = |i: usize| (picked == Some(i), on_pick(Some(i)));
    mouse_area(build(entries, false, Some(&pick))).on_exit(leave).into()
}

/// 키보드로 옮길 때 고를 다음 줄. 누를 수 없는 것은 건너뛰고, 끝에서는 반대쪽으로 돈다. `from` 이 없으면 그 방향의 첫 번째
pub fn step<M>(entries: &[Entry<'_, M>], from: Option<usize>, down: bool) -> Option<usize> {
    let open: Vec<usize> = entries.iter().enumerate().filter(|(_, e)| matches!(e, Entry::Item(_, _, Some(_)))).map(|(i, _)| i).collect();
    let (first, last) = (*open.first()?, *open.last()?);
    Some(match (from, down) {
        (None, true) => first,
        (None, false) => last,
        (Some(i), true) => open.iter().copied().find(|&n| n > i).unwrap_or(first),
        (Some(i), false) => open.iter().copied().rev().find(|&n| n < i).unwrap_or(last),
    })
}

/// 메뉴 전체 높이 (테두리·여백 포함)
pub fn height<M>(entries: &[Entry<'_, M>]) -> f32 {
    12.0 + entries.iter().map(|e| if matches!(e, Entry::Separator) { 11.0 } else { 30.0 }).sum::<f32>()
}

/// 줄 번호 → (골라져 있나, 마우스가 올라오면 보낼 것)
type Pick<'f, M> = &'f dyn Fn(usize) -> (bool, M);

fn build<'a, M: Clone + 'a>(entries: Vec<Entry<'a, M>>, shadow: bool, pick: Option<Pick<M>>) -> Element<'a, M> {
    let items = entries.into_iter().enumerate().map(|(i, e)| match e {
        Entry::Item(label, shortcut, msg) => item(label, shortcut, msg, pick.map(|p| p(i))),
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

fn item<'a, M: Clone + 'a>(label: &'a str, shortcut: &'a str, msg: Option<M>, pick: Option<(bool, M)>) -> Element<'a, M> {
    // 단축키는 이름보다 흐리게. 골라져 있으면 이름과 같은 색
    let on = pick.as_ref().is_some_and(|p| p.0);
    let shortcut = text(shortcut).size(seon_theme::font::BODY).style(move |t| {
        let p = crate::palette(t);
        text::Style { color: Some(color(if on { p.on_primary_container } else { p.on_surface_variant })) }
    });
    let content: Element<'a, M> = row![text(label).size(seon_theme::font::BODY), Space::new().width(Length::Fill), shortcut]
        .spacing(24)
        .align_y(Alignment::Center)
        .into();
    let item = surface(content, |p, s| {
        let fg = mix(color(p.on_surface), color(p.on_primary_container), s.hover);
        let bg = mix(Color::TRANSPARENT, color(p.primary_container), s.hover);
        // 누르는 동안 살짝 어둡게
        let bg = mix(bg, Color { a: bg.a, ..Color::BLACK }, 0.08 * s.press);
        let look = crate::Look::new(bg, fg).radius(radius::SM);
        if s.enabled > 0.5 { look } else { crate::Look { text: alpha(color(p.on_surface_variant), 0.5), ..look } }
    })
    .on_press_maybe(msg)
    .padding([0, 10])
    .height(30)
    .width(Length::Fill);
    match pick {
        Some((on, hover)) => item.pick(on, hover).into(),
        None => item.into(),
    }
}

/// 구분선: 얇은 선 (색은 테마를 따름)
fn separator<'a, M: 'a>() -> Element<'a, M> {
    container(Space::new().height(1).width(Length::Fill))
        .style(|t| container::Style { background: Some(color(crate::palette(t).hairline).into()), border: border::rounded(0), ..Default::default() })
        .into()
}

#[test]
fn keys_skip_what_cannot_be_pressed() {
    use Entry::{Item, Separator};
    let list = [Item("a", "", Some(())), Separator, Item("b", "", None), Item("c", "", Some(()))];
    assert_eq!(step(&list, None, true), Some(0));
    assert_eq!(step(&list, None, false), Some(3));
    assert_eq!(step(&list, Some(0), true), Some(3));
    assert_eq!(step(&list, Some(3), true), Some(0));
    assert_eq!(step(&list, Some(3), false), Some(0));
    assert_eq!(step::<()>(&[Separator], None, true), None);
}
