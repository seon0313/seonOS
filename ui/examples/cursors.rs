//! 마우스 포인터 모양 시험: 칸마다 다른 모양을 부탁한다. 컴포지터 안에서 띄워 본다.
//!   cargo run -p seon-ui --example cursors

use iced::mouse::Interaction::{self, *};
use iced::widget::{container, mouse_area, row, Column};
use iced::{border, Element, Length};
use seon_ui::{color, palette, radius, text, Mode};

const ALL: &[&[(&str, Interaction)]] = &[
    &[("기본", Idle), ("링크", Pointer), ("글자", Text), ("기다림", Wait), ("작업 중", Progress), ("숨김", Hidden)],
    &[("잡을 수 있음", Grab), ("잡는 중", Grabbing), ("옮기기", Move), ("스크롤", AllScroll), ("정밀 선택", Crosshair), ("칸 선택", Cell)],
    &[("가로", ResizingHorizontally), ("세로", ResizingVertically), ("대각선 ↗", ResizingDiagonallyUp), ("대각선 ↘", ResizingDiagonallyDown), ("열", ResizingColumn), ("행", ResizingRow)],
    &[("할 수 없음", NotAllowed), ("놓을 수 없음", NoDrop), ("복사", Copy), ("바로가기", Alias), ("메뉴", ContextMenu), ("도움말", Help)],
    &[("확대", ZoomIn), ("축소", ZoomOut)],
];

fn main() -> iced::Result {
    let mut app = iced::application(|| (), |_: &mut (), _: ()| {}, view)
        .title("포인터 시험")
        .theme(|_: &()| seon_ui::theme(Mode::Dark))
        .default_font(seon_theme::font::DEFAULT)
        .window_size((760.0, 420.0));
    for f in seon_theme::font::FILES {
        app = app.font(*f);
    }
    app.run()
}

fn view(_: &()) -> Element<'_, ()> {
    let cell = |&(name, shape): &(&'static str, Interaction)| {
        let card = container(text::body(name)).center(Length::Fill).style(|t| container::Style {
            background: Some(color(palette(t).surface_3).into()),
            border: border::rounded(radius::SM),
            ..Default::default()
        });
        mouse_area(card).interaction(shape).into()
    };
    let rows = ALL.iter().map(|r| row(r.iter().map(cell)).spacing(8).into());
    container(Column::with_children(rows).spacing(8)).padding(12).into()
}
