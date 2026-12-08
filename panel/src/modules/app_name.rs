//! 포커스된 앱 이름 (굵게). 메뉴 API 유무와 상관없이 항상 표시.

use iced::widget::text;
use iced::{font, Element, Font, Task};

use super::Module;
use crate::Message;

pub struct AppName {
    name: String,
}

impl Default for AppName {
    fn default() -> Self {
        Self { name: "데스크탑".into() }
    }
}

impl Module for AppName {
    fn update(&mut self, msg: &Message) -> Task<Message> {
        if let Message::Focus(f) = msg {
            self.name = match f.app_id.as_str() {
                "" if f.title.is_empty() => "데스크탑".into(),
                "" => f.title.clone(),
                id => desktop_name(id).unwrap_or_else(|| fallback(id)),
            };
        }
        Task::none()
    }

    fn view(&self) -> Option<Element<'_, Message>> {
        let bold = Font { weight: font::Weight::Bold, ..Font::DEFAULT };
        Some(text(&self.name).size(13).font(bold).into())
    }
}

/// <app_id>.desktop 의 Name[ko] 또는 Name
fn desktop_name(app_id: &str) -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let dirs = [format!("{home}/.local/share/applications"), "/usr/share/applications".into()];
    let file = dirs.iter().find_map(|d| std::fs::read_to_string(format!("{d}/{app_id}.desktop")).ok())?;
    let entry = file.split("\n[").next()?; // [Desktop Entry] 섹션만
    let get = |key: &str| entry.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=').map(str::to_owned));
    get("Name[ko]").or_else(|| get("Name"))
}

/// "org.mozilla.firefox" → "Firefox"
fn fallback(app_id: &str) -> String {
    let last = app_id.rsplit('.').next().unwrap_or(app_id);
    let mut c = last.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
