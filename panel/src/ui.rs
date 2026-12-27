//! 모듈이 그릴 때 쓰는 공용 도구. 글꼴·크기·색·페이드를 여기서 한 번에 적용해서
//! 모든 모듈이 같은 모양과 같은 애니메이션을 갖는다. 색은 지금 모드의 팔레트.

use std::time::{Duration, Instant};

use iced::widget::{container, image, text, Container, Image, Text};
use iced::{font, Color, Element};
use seon_anim::{preset, Animation};
use seon_theme::{radius, Palette};
use seon_ui::{color, mix, over, touch, Look, Surface};

pub const TEXT_SIZE: f32 = 13.0;
/// 항목 높이 (`.panel .item`)
pub const ITEM: f32 = 24.0;
/// 항목이 차례대로 나타나는 간격
const STAGGER: Duration = Duration::from_millis(45);

/// 한 모듈의 페이드 상태. 내용이 바뀐 시각부터 항목 i 는 i * STAGGER 뒤에 나타난다
pub struct Fx {
    pub changed: Instant,
    pub now: Instant,
    pub enabled: bool,
    pub palette: Palette,
    /// 펼쳐진 메뉴
    pub open_menu: Option<crate::dropdown::Owner>,
}

impl Fx {
    pub fn alpha(&self, i: usize) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        let start = self.changed + STAGGER * i as u32;
        Animation::starting_at(0.0, 1.0, preset::OPEN, start).value(self.now) as f32
    }

    pub fn text<'a>(&self, i: usize, s: impl text::IntoFragment<'a>) -> Text<'a> {
        text(s).size(TEXT_SIZE).color(Color { a: self.alpha(i), ..color(self.palette.on_surface) })
    }

    pub fn bold<'a>(&self, i: usize, s: impl text::IntoFragment<'a>) -> Text<'a> {
        self.text(i, s).font(seon_theme::font::weight(font::Weight::Bold))
    }

    /// SVG 아이콘 (흰 잉크는 지금 모드의 글자색으로 바뀐다)
    pub fn icon(&self, i: usize, svg_source: String, width: f32, height: f32) -> Image<image::Handle> {
        let c = self.palette.on_surface;
        seon_ui::icon(&seon_icons::ink(&svg_source, (c.0, c.1, c.2)), width, height).opacity(self.alpha(i))
    }

    /// 흐린 아이콘 (꺼짐)
    pub fn dim_icon(&self, i: usize, svg_source: String, width: f32, height: f32, dim: f32) -> Image<image::Handle> {
        self.icon(i, svg_source, width, height).opacity(self.alpha(i) * dim)
    }

    /// 페이드가 진행 중인가 (다음 프레임을 그려야 하나)
    pub fn animating(changed: Instant, now: Instant) -> bool {
        now.duration_since(changed) < preset::OPEN.duration + STAGGER * 12
    }
}

/// 누를 수 있는 항목: 알약. 호버/누름 때 상태 레이어가 부드럽게 들어온다 (메뉴가 펼쳐져 있으면 그대로 유지)
pub fn pill<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Surface<'a, M> {
    seon_ui::surface(content, |p, s| {
        let bg = over(over(Color::TRANSPARENT, p.hover, s.hover.max(s.on)), p.pressed, s.press);
        Look::new(bg, color(p.on_surface)).radius(radius::FULL)
    })
    .padding([0, 10])
    .height(ITEM)
}

/// 로고: 평소엔 바탕이 없고, 메뉴가 열려 있는 동안 진하다
pub fn logo<'a, M: 'a>(content: impl Into<Element<'a, M>>, open: bool) -> Surface<'a, M> {
    seon_ui::surface(content, |p, s| {
        let bg = mix(over(Color::TRANSPARENT, p.hover, s.hover), color(p.active), s.on);
        Look::new(over(bg, p.hover, s.press), color(p.on_surface)).radius(radius::FULL)
    })
    .selected(open)
    .padding([0, 6])
    .height(ITEM)
}

/// 누를 수 없는 항목도 같은 여백 (줄이 맞도록)
pub fn pad<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Container<'a, M> {
    container(content).padding([0, 6]).center_y(ITEM)
}

/// 상태 묶음 (Wi-Fi·Bluetooth·배터리): 늘 옅은 배경이 깔린 알약. 누르면 제어센터, 열려 있는 동안 더 진하다
pub fn status<'a, M: 'a>(content: impl Into<Element<'a, M>>, open: bool) -> Surface<'a, M> {
    seon_ui::surface(content, |p, s| {
        let bg = mix(color(p.hover), color(p.active), s.on);
        Look::new(touch(bg, &s), color(p.on_surface)).radius(radius::FULL)
    })
    .selected(open)
    .padding([0, 4])
    .height(ITEM)
}
