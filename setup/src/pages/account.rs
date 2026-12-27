//! 계정 생성. 적은 것은 실행부에 넘길 때까지 이 앱 안에만 있다.

use iced::widget::{column, container, row, stack, text};
use iced::{Alignment, Length, Padding};
use seon_login::Secret;

use crate::app::Field;
use crate::look::{say, Shade, W};
use crate::parts::{at, card, head, line, page, well, El};
use crate::{Message, Setup};

pub fn view(s: &Setup) -> El<'_> {
    let person = column![
        field(s, Field::Name, "이름", "로그인 화면에 표시되는 이름"),
        line(),
        field(s, Field::User, "계정 이름", "영문 소문자"),
        line(),
        field(s, Field::Password, "비밀번호", ""),
        line(),
        field(s, Field::Again, "비밀번호 확인", ""),
    ];
    let note = say("비밀번호를 잊어버리면 복구할 수 없습니다. 컴퓨터 이름은 같은 네트워크의 다른 기기에 표시됩니다.", 12.0, W::Normal);
    let note = container(note.line_height(1.6).wrapping(text::Wrapping::Word).quiet()).padding([0, 18]);
    let content = column![card(person, [4, 18]), card(field(s, Field::Host, "컴퓨터 이름", "seonos"), [4, 18]), note].spacing(12);
    page([head("계정 생성", "seonOS에 로그인할 때 사용합니다."), at(170.0, 132.0, 520.0, content)])
}

fn field<'a>(s: &'a Setup, f: Field, name: &'static str, hint: &'static str) -> El<'a> {
    let wrong = s.wrong(f).filter(|_| s.touched);
    let input = well(f.id(), hint, s.field(f), 34.0, wrong.is_some())
        .secure(matches!(f, Field::Password | Field::Again))
        .on_input(move |v| Message::Typed(f, Secret::new(v)))
        .on_submit(Message::Next);
    // 까닭은 칸의 오른쪽 끝에
    let why = container(say(wrong.unwrap_or_default(), 12.0, W::Medium).bad()).align_right(Length::Fill).center_y(34).padding(Padding { right: 12.0, ..Padding::ZERO });
    let name = container(say(name, 13.0, W::Semibold)).width(104);
    row![name, stack![input, why]].spacing(12).align_y(Alignment::Center).height(50).into()
}
