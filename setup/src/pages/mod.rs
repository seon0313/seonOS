//! 단계마다 화면 하나. 자리와 크기는 시트의 좌표 그대로다 (창 860×600).

mod account;
mod choose;
mod confirm;
mod disk;
mod display;
mod install;
mod theme;
mod wifi;

use iced::widget::{container, row, stack};
use iced::{Alignment, Element, Length, Padding};

use crate::app::{Page, STEPS};
use crate::parts::{button, ticks, window_buttons, El};
use crate::stage::Stage;
use crate::turn::Turn;
use crate::wrap::show;
use crate::{Message, Setup};

/// 시간대: 실행부에 넘기는 값과 보이는 이름. 고르는 화면은 없다
pub const TIMEZONE: (&str, &str) = ("Asia/Seoul", "서울");

pub fn view(s: &Setup) -> Element<'_, Message> {
    // Page 의 순서대로
    let pages = vec![choose::view(s), wifi::view(s), theme::view(s), display::view(s), account::view(s), disk::view(s), confirm::view(s), install::view(s)];
    let turn = Turn { pages, current: s.page as usize, slide: s.slide };
    // 창 단추는 독이 있을 때만 (들어갈 곳이 생긴 뒤에)
    let buttons = (s.desk && s.been).then(|| window_buttons(s.config.buttons, s.lights));
    Stage {
        intro: s.intro,
        docked: s.docked,
        desk: s.desk,
        blur: s.config.blur,
        content: stack![Element::from(turn), foot(s)].push(buttons).width(Length::Fill).height(Length::Fill).into(),
        dialog: confirm::sure(s),
        asking: s.sure,
        on_skip: Message::Skip,
    }
    .into()
}

/// 아래 줄: 이전, 단계 표시, 다음
fn foot(s: &Setup) -> El<'_> {
    let shown = s.page.step().is_some();
    // 사라지는 동안에는 있던 모습 그대로
    let step = s.page.step().unwrap_or(if s.page == Page::Choose { 0 } else { STEPS.len() - 1 });
    let offline = STEPS[step] == Page::Wifi && s.network.is_none();
    let label = match STEPS[step] {
        Page::Confirm => "설치",
        _ if s.fixing => "완료",
        _ if offline => "건너뛰기",
        _ => "계속",
    };
    let next = button(label, !offline, (STEPS[step] != Page::Disk || s.disk.is_some()).then_some(Message::Next));
    let side = |c: El<'static>| container(c).width(160);
    let line = row![side(button("이전", false, Some(Message::Back))), container(ticks(STEPS.len(), step)).center_x(Length::Fill), side(next).align_x(Alignment::End)];
    let line = container(line.align_y(Alignment::Center)).padding(Padding { left: 24.0, right: 24.0, bottom: 8.0, top: 0.0 }).center_y(68).width(Length::Fill);
    let line = container(show(line, shown)).padding(Padding { top: 532.0, ..Padding::ZERO });
    line.into()
}
