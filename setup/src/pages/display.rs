//! 화면 및 창: 배율과 창 단추의 자리를 작은 창으로 미리 보여준다. 배율은 설치한 뒤부터 쓴다.

use iced::widget::{column, container, row, stack, Space};
use iced::{border, Alignment, Border, Length, Padding, Shadow, Size, Vector};
use seon_config::{ButtonSide, Mode};
use seon_icons::Glyph;
use seon_ui::{color};

use crate::look::{say, Shade, W};
use crate::parts::{at, card, choice, head, line, page, scene, windows_mark, El};
use crate::wrap::zoom;
use crate::{Message, Setup};

const SCALES: [f64; 4] = [1.0, 1.25, 1.5, 2.0];
/// 미리보기 상자, 그 안에서 100% 일 때 창의 배율
const BOX: (u32, u32) = (400, 210);
const ZOOM: f64 = 0.375;

pub fn view(s: &Setup) -> El<'_> {
    let setting = |name, hint: String, control| {
        let text = column![say(name, 13.0, W::Semibold), say(hint, 12.0, W::Normal).quiet()].spacing(2);
        row![container(text).width(Length::Fill), control].align_y(Alignment::Center).height(58)
    };
    let percent = |k: f64| format!("{}%", (k * 100.0).round() as u32);
    let scales = SCALES.map(|k| (percent(k), s.scale == k, Message::Scale(k)));
    let sides = [(ButtonSide::Left, "왼쪽"), (ButtonSide::Right, "오른쪽")].map(|(b, name)| (name.to_string(), s.config.buttons == b, Message::Side(b)));
    let rows = column![
        setting("화면 배율", format!("권장: {}", percent(s.config.scale)), choice(scales, 13.0)),
        line(),
        setting("창 버튼 위치", "닫기·최소화·최대화 버튼".into(), choice(sides, 18.0)),
    ];
    let content = column![preview(s), container(card(rows, [2, 18])).width(520)].spacing(22).align_x(Alignment::Center);
    page([head("화면 및 창", ""), at(0.0, 124.0, 860.0, container(content).center_x(Length::Fill))])
}

fn preview(s: &Setup) -> El<'_> {
    let buttons: El = match s.config.buttons {
        ButtonSide::Left => {
            use seon_theme::color::{CLOSE, MAXIMIZE, MINIMIZE};
            let light = |c: seon_theme::Rgba| container(Space::new()).width(14).height(14).style(move |_| container::Style { background: Some(color(c.faded(seon_ui::motion::opacity())).into()), border: border::rounded(7), ..Default::default() }).into();
            container(row([CLOSE, MINIMIZE, MAXIMIZE].map(light)).spacing(9)).padding([0, 16]).center_y(44).into()
        }
        ButtonSide::Right => container(row([Glyph::Minimize, Glyph::Square, Glyph::Close].map(|g| windows_mark(g, 50.6, 44.0)))).align_right(Length::Fill).into(),
    };
    let text = column![say("미리보기", 34.0, W::Bold).line_height(1.2), say("텍스트와 버튼, 창이\n이 크기로 표시됩니다.", 22.0, W::Normal).line_height(1.5).hint()].spacing(12);
    let window = container(column![buttons, container(text).padding([14, 32])]).width(480).height(250).style(|t| {
        let p = seon_ui::palette(t);
        let shadow = p.shadow_window[0];
        container::Style {
            background: Some(color(p.surface_1).into()),
            border: Border { radius: 14.0.into(), width: 1.0, color: color(p.hairline) },
            text_color: Some(color(p.on_surface)),
            shadow: Shadow { color: color(shadow.color.faded(seon_ui::motion::opacity())), offset: Vector::new(0.0, shadow.y), blur_radius: shadow.blur },
            ..Default::default()
        }
    });
    let size = Size::new(BOX.0 as f32, BOX.1 as f32);
    // 테두리: 그림 바깥으로 1
    let edge = container(Space::new()).width(size.width + 2.0).height(size.height + 2.0).style(|t| container::Style { border: Border { radius: 15.0.into(), width: 1.0, color: color(seon_ui::palette(t).hairline) }, ..Default::default() });
    let inner = stack![scene(s.config.wallpaper, s.config.mode == Mode::Dark, BOX.0, BOX.1, 14), zoom(window, size, (ZOOM * s.scale) as f32)];
    container(stack![container(inner).padding(1), edge]).padding(Padding::ZERO).into()
}
