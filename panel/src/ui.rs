//! 모듈이 그릴 때 쓰는 공용 도구. 글꼴·크기·페이드를 여기서 한 번에 적용해서
//! 모든 모듈이 같은 모양과 같은 애니메이션을 갖는다.

use std::time::{Duration, Instant};

use iced::widget::{button, container, svg, text, Button, Container, Svg, Text};
use iced::{border, font, Color, Element, Font};
use seon_anim::{preset, Animation};
use seon_theme::{color, radius};

pub const TEXT_SIZE: f32 = 13.0;
/// 항목이 차례대로 나타나는 간격
const STAGGER: Duration = Duration::from_millis(45);

/// 한 모듈의 페이드 상태. 내용이 바뀐 시각부터 항목 i 는 i * STAGGER 뒤에 나타난다
pub struct Fx {
    pub changed: Instant,
    pub now: Instant,
    pub enabled: bool,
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
        text(s).size(TEXT_SIZE).color(Color { a: self.alpha(i), ..color::ON_SURFACE.into() })
    }

    pub fn bold<'a>(&self, i: usize, s: impl text::IntoFragment<'a>) -> Text<'a> {
        self.text(i, s).font(Font { weight: font::Weight::Bold, ..Font::DEFAULT })
    }

    /// SVG 아이콘 (높이 기준)
    pub fn icon(&self, i: usize, svg_source: String, width: f32, height: f32) -> Svg<'static> {
        svg(svg::Handle::from_memory(svg_source.into_bytes())).width(width).height(height).opacity(self.alpha(i))
    }

    /// 페이드가 진행 중인가 (다음 프레임을 그려야 하나)
    pub fn animating(changed: Instant, now: Instant) -> bool {
        now.duration_since(changed) < preset::OPEN.duration + STAGGER * 12
    }
}

/// 패널 항목 공통 모양: 알약. 누를 수 있는 항목은 호버 때 살짝 밝아진다 (상태 레이어)
pub fn pill<'a, M: Clone + 'a>(content: impl Into<Element<'a, M>>) -> Button<'a, M> {
    button(content).padding([3, 10]).style(|_, status| button::Style {
        background: match status {
            button::Status::Hovered => Some(Color::from(color::HOVER).into()),
            button::Status::Pressed => Some(Color::from(color::PRESSED).into()),
            _ => None,
        },
        border: border::rounded(radius::FULL),
        ..Default::default()
    })
}

/// 누를 수 없는 항목도 같은 여백 (줄이 맞도록)
pub fn pad<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Container<'a, M> {
    container(content).padding([3, 6])
}
