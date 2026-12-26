//! 상단바 아래에 뜨는 레이어 표면(앱 메뉴, 제어센터)의 열고 닫기.
//!
//! 나타나고 사라지는 움직임은 컴포지터가 그린다. 닫을 때는 먼저 "숨기기"를 알리고, 다 사라질 즈음 표면을 없앤다.
//! 그 사이 다시 열면 "보이기"만 알려서, 지금 모습에서 그대로 되돌아온다.

use std::time::{Duration, Instant};

use iced::{window, Task};
use iced_layershell::reexport::{KeyboardInteractivity, Layer, NewLayerShellSettings};
use seon_anim::preset;
use seon_ipc::{client, Request};

use crate::Message;

pub struct Popup {
    pub id: window::Id,
    layer: &'static str,
    /// 닫기 시작한 시각
    closing: Option<Instant>,
}

impl Popup {
    pub fn open(layer: &'static str, settings: NewLayerShellSettings) -> (Self, Task<Message>) {
        let id = window::Id::unique();
        let settings = NewLayerShellSettings {
            layer: Layer::Overlay,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            namespace: Some(layer.into()),
            ..settings
        };
        (Self { id, layer, closing: None }, Task::done(Message::NewLayerShell { settings, id }))
    }

    pub fn is_open(&self) -> bool {
        self.closing.is_none()
    }

    /// 사라지기 시작. 다 사라지면 `Message::PopupGone`
    pub fn close(&mut self) -> Task<Message> {
        if !self.is_open() {
            return Task::none();
        }
        self.closing = Some(Instant::now());
        client::send(Request::Hide(self.layer.into()));
        let (id, wait) = (self.id, if seon_ui::motion::enabled() { preset::CLOSE.duration + Duration::from_millis(30) } else { Duration::ZERO });
        Task::perform(tokio::time::sleep(wait), move |_| Message::PopupGone(id))
    }

    /// 닫히는 중이었으면 되돌리기
    pub fn reopen(&mut self) {
        if self.closing.take().is_some() {
            client::send(Request::Show(self.layer.into()));
        }
    }

    /// `PopupGone` 이 왔을 때 정말 없앨 때가 됐나 (그 사이 다시 열렸을 수 있다)
    pub fn is_gone(&self) -> bool {
        self.closing.is_some_and(|t| !seon_ui::motion::enabled() || t.elapsed() >= preset::CLOSE.duration)
    }

    /// 표면 없애기
    pub fn remove(self) -> Task<Message> {
        Task::done(Message::RemoveWindow(self.id))
    }
}
