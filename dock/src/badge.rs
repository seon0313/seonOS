//! 설치 앱의 아이콘: 위에 뜨는 말풍선("seonOS 설치", "46%")과 아이콘 안의 진행 막대. 무엇을 보일지는 설치 앱이 알려준다.

use std::time::Instant;

use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::{renderer, Renderer as _};
use iced::{alignment, font, Background, Border, Color, Point, Rectangle, Size};
use seon_anim::{lerp, Animation, Preset};
use seon_anim::preset::{ms, MICRO, OPEN};
use seon_ipc::{Plate, Rect, Shade};
use seon_theme::{Palette, Rgba};
use seon_ui::motion::{self, Tween};
use seon_ui::{alpha, color};

use crate::bar::{Place, Renderer};

const HEIGHT: f32 = 26.0;
const PADDING: f32 = 12.0;
const RADIUS: f32 = 9.0;
/// 아이콘 위로 떨어진 거리, 나타날 때 올라오는 거리
const GAP: f32 = 18.0;
const RISE: f32 = 4.0;
const SHOW: Preset = OPEN;

/// 막대: 48 크기의 아이콘 안에서 (왼쪽, 아래, 폭, 높이)
const BAR: (f32, f32, f32, f32) = (6.0, 5.0, 36.0, 5.0);
const TRACK: Rgba = Rgba(27, 27, 33, 0.22);
const FILL: Rgba = Rgba(0x46, 0x56, 0xa8, 1.0);

type Paragraph = <Renderer as text::Renderer>::Paragraph;

#[derive(Default)]
pub struct Badge {
    /// 사라지는 동안에도 마지막 글이 보인다
    text: String,
    paragraph: Paragraph,
    shown: Option<Tween>,
    /// 막대의 길이. 띄엄띄엄 오는 소식 사이를 메운다
    progress: Option<Animation>,
    /// 지금 그릴 자리
    tag: Option<(Rectangle, f32)>,
    icon: Rectangle,
    now: Option<Instant>,
}

impl Badge {
    pub fn prepare(&mut self, tag: &str, progress: Option<f32>, icon: Rectangle, place: &Place, now: Instant) {
        if !tag.is_empty() && tag != self.text {
            self.text = tag.into();
            self.paragraph = Paragraph::with_text(text::Text {
                content: tag,
                bounds: Size::INFINITE,
                size: 12.0.into(),
                line_height: text::LineHeight::default(),
                font: seon_theme::font::weight(font::Weight::Semibold),
                align_x: text::Alignment::Left,
                align_y: alignment::Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            });
        }
        let shown = self.shown.get_or_insert_with(|| Tween::new(false, SHOW));
        shown.set(!tag.is_empty(), now);
        let t = shown.get(now);
        let width = place.snap(self.paragraph.min_bounds().width + 2.0 * PADDING);
        let y = icon.y - GAP - HEIGHT + RISE * (1.0 - t);
        self.tag = (t > 0.0).then(|| (Rectangle { x: place.snap(icon.center_x() - width / 2.0), y: place.snap(y), width, height: HEIGHT }, t));

        self.progress = progress.map(|to| {
            let to = to as f64;
            let mut bar = self.progress.unwrap_or(Animation::starting_at(to, to, MICRO, now));
            if bar.to != to {
                bar.retarget(to, now);
                bar.duration = ms(200);
            }
            bar
        });
        (self.icon, self.now) = (icon, Some(now));
    }

    pub fn shown(&self) -> bool {
        self.tag.is_some()
    }

    pub fn busy(&self, now: Instant) -> bool {
        self.shown.is_some_and(|s| s.busy(now)) || motion::enabled() && self.progress.is_some_and(|p| !p.is_done(now))
    }

    pub fn plate(&self) -> Option<Plate> {
        self.tag.map(|(r, alpha)| Plate { rect: Rect::new(r.x, r.y, r.width, r.height), radius: RADIUS, shade: Shade::Float, lift: 0.0, alpha })
    }

    pub fn draw_progress(&self, r: &mut Renderer) {
        let (Some(bar), Some(now)) = (self.progress, self.now) else { return };
        let done = if motion::enabled() { bar.value(now) } else { bar.to };
        let k = self.icon.width / 48.0;
        let (x, bottom, width, height) = (BAR.0 * k, BAR.1 * k, BAR.2 * k, BAR.3 * k);
        let track = Rectangle { x: self.icon.x + x, y: self.icon.y + self.icon.height - bottom - height, width, height };
        let fill = Rectangle { width: lerp(height as f64, width as f64, done) as f32, ..track };
        // 그림 위에 그리려면 층이 하나 더 필요하다
        r.with_layer(self.icon, |r| {
            for (bounds, c) in [(track, TRACK), (fill, FILL)] {
                let border = Border { radius: (height / 2.0).into(), ..Default::default() };
                r.fill_quad(renderer::Quad { bounds, border, ..Default::default() }, Background::Color(color(c)));
            }
        });
    }

    pub fn draw_tag(&self, r: &mut Renderer, p: &Palette, material: Rgba, viewport: Rectangle) {
        let Some((tag, t)) = self.tag else { return };
        let fade = |c: Color| alpha(c, t);
        let border = Border { radius: RADIUS.into(), width: 1.0, color: fade(seon_ui::edge(material, p)) };
        r.fill_quad(renderer::Quad { bounds: tag, border, ..Default::default() }, Background::Color(fade(color(material))));
        let text = self.paragraph.min_bounds();
        let at = Point::new(tag.center_x() - text.width / 2.0, tag.center_y() - text.height / 2.0);
        r.fill_paragraph(&self.paragraph, at, fade(color(p.on_surface)), viewport);
    }
}
