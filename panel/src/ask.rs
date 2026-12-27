//! 확인 창: 재시동, 시스템 종료, 로그아웃 전에 닫힐 앱을 보여주고 한 번 더 묻는다. 못 했을 때 까닭도 여기서 알린다.
//!
//! 화면 한가운데 레이어 표면("seon-ask"). 뒤를 어둡게 하고 나머지를 막는 것은 컴포지터가 한다.
//! Enter 로 고르고, Tab 이나 화살표로 단추를 옮기고, Esc 로 취소한다.

use std::time::Duration;

use iced::keyboard::key::Named;
use iced::widget::{column, container, image, row, text, Space};
use iced::{border, font::Weight, window, Alignment, Border, Element, Length, Task};
use iced_layershell::reexport::{Anchor, NewLayerShellSettings};
use seon_apps::Picture;
use seon_theme::{dialog, font, radius};
use seon_ui::{button, color, Kind};

use crate::plate::Plate;
use crate::popup::Popup;
use crate::system::session::{self, End, Trouble};
use crate::Message;

const LAYER: &str = "seon-ask";
/// 가장 긴 내용도 들어가는 높이. 판은 이 안에서 내용만큼만
const HEIGHT: u32 = 320;
/// 아이콘을 이만큼까지 늘어놓고, 넘치면 마지막 자리에 나머지 수
const MAX_ICONS: usize = 6;
/// 키보드로 고른 단추의 테두리: 단추에서 2 떨어져서 2 굵기
const RING: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// 재시동, 시스템 종료
    End(End),
    LogOut,
    /// 못 했다고 알리기
    Failed(End, Trouble),
}

impl Question {
    fn title(self) -> &'static str {
        match self {
            Question::End(End::Sleep) => "잠자기를 시작하겠습니까?",
            Question::End(End::Restart) => "재시동하겠습니까?",
            Question::End(End::Off) => "시스템을 종료하겠습니까?",
            Question::LogOut => "로그아웃하겠습니까?",
            Question::Failed(End::Sleep, _) => "잠자기 실패",
            Question::Failed(End::Restart, _) => "재시동 실패",
            Question::Failed(End::Off, _) => "시스템 종료 실패",
        }
    }

    fn yes(self) -> &'static str {
        match self {
            Question::End(End::Sleep) => "잠자기",
            Question::End(End::Restart) => "재시동",
            Question::End(End::Off) => "시스템 종료",
            Question::LogOut => "로그아웃",
            Question::Failed(..) => "확인",
        }
    }
}

fn reason(t: Trouble) -> &'static str {
    match t {
        Trouble::Unsupported => "이 컴퓨터에서 지원되지 않습니다.",
        Trouble::Denied => "이 작업을 할 권한이 없습니다.",
        Trouble::Busy => "다른 앱이 이 작업을 차단하고 있습니다.\n잠시 후 다시 시도하십시오.",
        Trouble::Late => "시스템이 응답하지 않습니다.\n잠시 후 다시 시도하십시오.",
        Trouble::Other => "시스템 오류가 발생했습니다.\n잠시 후 다시 시도하십시오.",
    }
}

/// 띄우기 전에 준비할 것: 할 수 있는 일인지, 열려 있는 앱의 아이콘. 적어도 `wait` 만큼은 걸린다 (메뉴가 사라지는 동안)
pub async fn prepare(question: Question, windows: Vec<String>, scale: f32, wait: Duration) -> (Question, Vec<Picture>) {
    let ready = async {
        if let Question::End(end) = question {
            if let Err(trouble) = session::allowed(end).await {
                return (Question::Failed(end, trouble), vec![]);
            }
        }
        (question, pictures(windows, scale).await)
    };
    tokio::join!(ready, tokio::time::sleep(wait)).0
}

pub async fn pictures(windows: Vec<String>, scale: f32) -> Vec<Picture> {
    let side = (dialog::ICON * scale).round() as u32;
    tokio::task::spawn_blocking(move || seon_apps::running::pictures(&windows, side)).await.unwrap_or_default()
}

pub struct Ask {
    popup: Popup,
    question: Question,
    apps: Vec<Picture>,
    /// 지금 고른 단추가 "예" 인가
    yes: bool,
    /// 키보드로 단추를 옮겼다 → 테두리를 보여준다
    ring: bool,
}

impl Ask {
    pub fn open(question: Question, apps: Vec<Picture>) -> (Self, Task<Message>) {
        let settings = NewLayerShellSettings { size: Some((dialog::WIDTH as u32, HEIGHT)), exclusive_zone: Some(-1), anchor: Anchor::empty(), ..Default::default() };
        let (popup, task) = Popup::open(LAYER, settings);
        (Self { popup, question, apps, yes: true, ring: false }, task)
    }

    pub fn id(&self) -> window::Id {
        self.popup.id
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn is_gone(&self) -> bool {
        self.popup.is_gone()
    }

    pub fn close(&mut self) -> Task<Message> {
        self.popup.close()
    }

    /// 닫히는 중에 다시 묻기
    pub fn reopen(&mut self, question: Question, apps: Vec<Picture>) {
        (self.question, self.apps, self.yes, self.ring) = (question, apps, true, false);
        self.popup.reopen();
    }

    pub fn remove(self) -> Task<Message> {
        self.popup.remove()
    }

    /// 묻는 사이에 앱이 닫히거나 열렸다
    pub fn set_apps(&mut self, apps: Vec<Picture>) {
        if self.is_open() && !matches!(self.question, Question::Failed(..)) {
            self.apps = apps;
        }
    }

    /// 하기로 했으면 무엇을 (알리기만 하는 창이면 None)
    pub fn agreed(&self) -> Option<Question> {
        Some(self.question).filter(|q| self.is_open() && !matches!(q, Question::Failed(..)))
    }

    pub fn key(&mut self, key: Named) -> Task<Message> {
        if !self.is_open() {
            return Task::none();
        }
        match key {
            Named::Enter | Named::Space => return Task::done(Message::Answer(self.yes)),
            Named::Tab => self.yes = !self.yes,
            Named::ArrowLeft => self.yes = false,
            Named::ArrowRight => self.yes = true,
            _ => return Task::none(),
        }
        self.yes |= matches!(self.question, Question::Failed(..));
        self.ring = true;
        Task::none()
    }

    pub fn view(&self, blur: bool) -> Element<'_, Message> {
        let title = text(self.question.title()).size(17).line_height(1.35).font(font::weight(Weight::Bold));
        let mut content = column![title].width(Length::Fill).align_x(Alignment::Center);
        let hint = |s: String| {
            let style = |t: &iced::Theme| text::Style { color: Some(color(seon_ui::palette(t).hint)) };
            text(s).size(font::BODY).line_height(1.5).align_x(Alignment::Center).style(style)
        };
        content = match self.question {
            Question::Failed(_, trouble) => content.push(Space::new().height(8)).push(hint(reason(trouble).into())),
            _ if self.apps.is_empty() => content.push(Space::new().height(8)).push(hint("열려 있는 앱이 없습니다.".into())),
            _ => content
                .push(Space::new().height(18))
                .push(self.icons())
                .push(Space::new().height(14))
                .push(hint(format!("열려 있는 앱 {}개가 종료됩니다.\n저장하지 않은 작업은 손실될 수 있습니다.", self.apps.len()))),
        };
        let answer = |yes: bool| {
            let (label, kind) = if yes { (self.question.yes(), Kind::Filled) } else { ("취소", Kind::Tonal) };
            let b = button(label, kind).width(dialog::BUTTON).center_x().on_press(Message::Answer(yes));
            ringed(b, self.ring && self.yes == yes)
        };
        let mut answers = row![].spacing(dialog::BUTTON_GAP - 2.0 * RING);
        if !matches!(self.question, Question::Failed(..)) {
            answers = answers.push(answer(false));
        }
        content = content.push(Space::new().height(22.0 - RING)).push(answers.push(answer(true)));
        let pad = iced::Padding { top: dialog::PADDING, bottom: dialog::PADDING - RING, ..Default::default() };
        let plate = Plate { content: container(content).padding(pad).into(), layer: LAYER, radius: dialog::RADIUS, blur };
        container(plate).height(Length::Fill).padding(iced::Padding { bottom: 2.0 * dialog::LIFT, ..Default::default() }).center_y(Length::Fill).into()
    }

    fn icons(&self) -> Element<'_, Message> {
        let shown = if self.apps.len() > MAX_ICONS { MAX_ICONS - 1 } else { self.apps.len() };
        let icons = self.apps[..shown].iter().map(|p| image(p.handle.clone()).width(dialog::ICON).height(dialog::ICON).into());
        let mut icons = row(icons).spacing(dialog::ICON_GAP);
        if shown < self.apps.len() {
            let more = text(format!("+{}", self.apps.len() - shown)).size(font::BODY).font(font::weight(Weight::Semibold));
            let more = container(more).center(dialog::ICON).style(|t| {
                let p = seon_ui::palette(t);
                container::Style { background: Some(color(p.picked).into()), border: border::rounded(radius::MD), ..Default::default() }
            });
            icons = icons.push(more);
        }
        icons.into()
    }
}

/// 키보드로 고른 단추의 테두리 (자리는 늘 차지한다)
fn ringed<'a>(content: impl Into<Element<'a, Message>>, on: bool) -> Element<'a, Message> {
    let border = Border { radius: radius::FULL.into(), width: if on { 2.0 } else { 0.0 }, color: color(seon_theme::color::FOCUS) };
    container(content).padding(RING).style(move |_| container::Style { border, ..Default::default() }).into()
}
