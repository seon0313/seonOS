//! 컴포지터 ↔ 셸 UI 통신.
//! 유닉스 소켓에 한 줄 = 메시지 하나, 필드는 탭으로 구분.
//!
//! 컴포지터 → 셸 UI (`Event`):
//!   focus <TAB> app_id <TAB> title <TAB> menu_kind <TAB> menu_service <TAB> menu_path
//!   windows <TAB> app_id <TAB> app_id ...   (열려 있는 창. 최소화된 것도 포함)
//!   launcher <TAB> 0 | 1 <TAB> 쓸 수 있는 높이   (런처가 열림 / 닫힘)
//!   log-out   (Super+Esc: 로그아웃할지 물어 달라)
//!   login <TAB> who <TAB> 계정 <TAB> 보일 이름 … | appear | refused <TAB> 까닭 | leave   (로그인 화면, `Greeting`)
//!   setup <TAB> …   (설치 앱, `Setup`)
//! 셸 UI → 컴포지터 (`Request`):
//!   shows-menu   (앱 메뉴를 대신 띄우는 클라이언트. 연결된 동안 앱은 자기 메뉴바를 숨긴다)
//!   shape <TAB> 레이어 이름 <TAB> 마우스를 받는 곳 <TAB> 재질 판들   (shape.rs)
//!   launcher <TAB> 0 | 1   (런처를 열거나 닫아 달라. 키보드는 컴포지터가 옮긴다)
//!   copy <TAB> 글   (클립보드에 넣는다. 셸 UI 가 바로 닫혀도 남는다)
//!   curtain <TAB> none | sleep | off | log-out   (끝나는 화면으로 넘어가기 / 되돌리기)
//!   may-log-out <TAB> 0 | 1   (로그아웃할지 묻고 있다: 로그인 화면을 미리 준비해 두면 바로 넘어갈 수 있다)
//!   login-check <TAB> 계정 <TAB> 비밀번호   (로그인 화면. 컴포지터는 확인하는 곳에 넘기기만 한다)
//!   login-left   (로그인 요소가 모두 사라졌다)
//!   setup <TAB> …   (설치 앱. 컴포지터가 듣고, 다른 셸 UI 에도 그대로 전한다)
//!   show | hide <TAB> 레이어 이름   (창을 없애기 전에 사라지는 애니메이션)
//!
//! 셸 UI 쪽 연결은 client.rs 가 맡는다.

pub mod client;
pub mod shape;
pub use shape::{Plate, Rect, Shade, Shape};

use std::path::PathBuf;

use seon_login::{Person, Refused, Secret};

/// 컴포지터가 보내는 것
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Focus(Focus),
    /// 열려 있는 창들의 app_id
    Windows(Vec<String>),
    /// 런처를 열거나 닫을 때 (Super+Space, 바깥 클릭, 다른 창으로 포커스가 감).
    /// room = 화면 아래 끝에서 상단바까지의 높이 (논리 픽셀)
    Launcher { open: bool, room: f32 },
    /// 로그아웃할지 물어 달라 (Super+Esc)
    LogOut,
    Login(Greeting),
    Setup(Setup),
}

/// 설치 앱(seon-setup), 독, 상단바, 컴포지터가 주고받는 것
#[derive(Clone, Debug, PartialEq)]
pub enum Setup {
    /// 컴포지터 → 설치 앱: 배경이 그려졌다. 이제 나타나라
    Appear,
    /// 설치 앱: 상단바와 독을 보여 달라 (Try seonOS)
    Desktop,
    /// 설치 앱 → 독: 아이콘 위의 말풍선(비우면 없음)과 진행 막대(0~1, 없으면 숨김)
    Dock { tag: String, progress: Option<f32> },
    /// 독 → 설치 앱: 독의 아이콘을 눌렀다. 창으로 나와라
    Show,
    /// 컴포지터 → 설치 앱: 다른 창이나 런처가 앞으로 왔다. 독으로 들어가라
    Hide,
    /// 설치 앱, 상단바: 재시동 (true) / 시스템 종료. 설치 앱을 시험하는 중에는 화면만 넘어간다
    End { restart: bool },
}

impl Setup {
    pub fn to_line(&self) -> String {
        match self {
            Self::Appear => "setup\tappear\n".into(),
            Self::Desktop => "setup\tdesktop\n".into(),
            Self::Dock { tag, progress } => {
                let progress = progress.map_or(String::new(), |p| p.to_string());
                format!("setup\tdock\t{}\t{progress}\n", tag.replace(['\t', '\n'], " "))
            }
            Self::Show => "setup\tshow\n".into(),
            Self::Hide => "setup\thide\n".into(),
            Self::End { restart } => format!("setup\t{}\n", if *restart { "restart" } else { "off" }),
        }
    }

    fn from_fields(fields: &str) -> Option<Self> {
        match fields.split_once('\t').unwrap_or((fields, "")) {
            ("appear", _) => Some(Self::Appear),
            ("desktop", _) => Some(Self::Desktop),
            ("dock", rest) => {
                let (tag, progress) = rest.split_once('\t')?;
                Some(Self::Dock { tag: tag.into(), progress: progress.parse().ok() })
            }
            ("show", _) => Some(Self::Show),
            ("hide", _) => Some(Self::Hide),
            ("restart", _) => Some(Self::End { restart: true }),
            ("off", _) => Some(Self::End { restart: false }),
            _ => None,
        }
    }
}

/// 설치 앱과 함께 켜졌을 때 셸 UI 가 물려받는 환경 변수. 독의 끝에 설치 앱이 놓인다
pub const SETUP: &str = "SEONOS_SETUP";
/// 그 값: 시험하는 중 (컴포지터를 창으로). 설치는 가짜이고, 재시동과 시스템 종료는 화면만 넘어간다
pub const REHEARSAL: &str = "rehearsal";
/// 그 값: 진짜 설치 디스크
pub const LIVE: &str = "live";

pub fn in_setup() -> bool {
    std::env::var_os(SETUP).is_some()
}

pub fn rehearsing() -> bool {
    std::env::var_os(SETUP).is_some_and(|v| v == REHEARSAL)
}

/// 로그인 화면에게
#[derive(Clone, Debug, PartialEq)]
pub enum Greeting {
    /// 로그인할 수 있는 사람들. 맨 앞이 마지막에 로그인한 사람
    Who(Vec<Person>),
    /// 배경만 남았다. 이제 나타나라
    Appear,
    Refused(Refused),
    /// 들어갈 준비가 됐다. 사라져라
    Leave,
}

impl Greeting {
    pub fn to_line(&self) -> String {
        match self {
            Self::Who(people) => {
                let clean = |s: &str| s.replace(['\t', '\n'], " ");
                let fields: String = people.iter().map(|p| format!("\t{}\t{}", clean(&p.user), clean(&p.name))).collect();
                format!("login\twho{fields}\n")
            }
            Self::Appear => "login\tappear\n".into(),
            Self::Refused(why) => format!("login\trefused\t{}\n", why.id()),
            Self::Leave => "login\tleave\n".into(),
        }
    }

    fn from_fields(fields: &str) -> Option<Self> {
        match fields.split_once('\t').unwrap_or((fields, "")) {
            ("who", rest) => Some(Self::Who(Person::from_fields(rest))),
            ("appear", _) => Some(Self::Appear),
            ("refused", why) => Some(Self::Refused(Refused::from_id(why))),
            ("leave", _) => Some(Self::Leave),
            _ => None,
        }
    }
}

impl Event {
    pub fn from_line(line: &str) -> Option<Self> {
        let line = line.trim_end_matches('\n');
        if line == LOG_OUT {
            return Some(Self::LogOut);
        }
        match line.split_once('\t') {
            Some(("windows", ids)) => Some(Self::Windows(ids.split('\t').filter(|s| !s.is_empty()).map(Into::into).collect())),
            Some(("setup", rest)) => Setup::from_fields(rest).map(Self::Setup),
            Some(("login", rest)) => Greeting::from_fields(rest).map(Self::Login),
            Some(("launcher", rest)) => {
                let (open, room) = rest.split_once('\t')?;
                Some(Self::Launcher { open: open == "1", room: room.parse().ok()? })
            }
            _ => Focus::from_line(line).map(Self::Focus),
        }
    }
}

pub fn windows_line(ids: &[String]) -> String {
    let ids: Vec<String> = ids.iter().map(|s| s.replace(['\t', '\n'], " ")).collect();
    format!("windows\t{}\n", ids.join("\t"))
}

/// 로그아웃할지 물어 달라는 줄
pub const LOG_OUT: &str = "log-out";

pub fn launcher_line(open: bool, room: f32) -> String {
    format!("launcher\t{}\t{room}\n", open as u8)
}

/// 끝나는 화면: 창과 셸이 사라지고
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curtain {
    /// 보통 화면
    #[default]
    None,
    /// 검은 화면. 깨어나면 되돌린다
    Sleep,
    /// 검은 화면 + 로고 (재시동, 시스템 종료)
    Off,
    /// 바탕화면만 남고, 로그인 화면으로
    LogOut,
}

impl Curtain {
    const ALL: [(Self, &str); 4] = [(Self::None, "none"), (Self::Sleep, "sleep"), (Self::Off, "off"), (Self::LogOut, "log-out")];
}

/// 셸 UI 가 보내는 것
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    ShowsMenu,
    /// 이 레이어의 재질 판 모양과 마우스를 받는 곳. 레이어의 다음 프레임부터 적용된다
    Shape(String, Shape),
    /// 사라지는 애니메이션 시작 (끝나면 셸 UI 가 창을 없앤다)
    Hide(String),
    /// 사라지는 중이면 되돌리기
    Show(String),
    /// 런처 열기 / 닫기
    Launcher(bool),
    /// 클립보드에 넣기 (한 줄)
    Copy(String),
    Curtain(Curtain),
    /// 로그아웃할지 묻기 시작했다 / 안 하기로 했다
    MayLogOut(bool),
    /// 로그인: 계정, 비밀번호
    LoginCheck(String, Secret),
    /// 로그인 요소가 모두 사라졌다
    LoginLeft,
    Setup(Setup),
}

impl Request {
    pub fn to_line(&self) -> String {
        match self {
            Self::ShowsMenu => "shows-menu\n".into(),
            Self::Shape(layer, shape) => format!("shape\t{layer}\t{shape}\n"),
            Self::Hide(layer) => format!("hide\t{layer}\n"),
            Self::Show(layer) => format!("show\t{layer}\n"),
            Self::Copy(text) => format!("copy\t{}\n", text.replace('\n', " ")),
            Self::Curtain(c) => format!("curtain\t{}\n", Curtain::ALL.iter().find(|a| a.0 == *c).map_or("none", |a| a.1)),
            Self::MayLogOut(may) => format!("may-log-out\t{}\n", *may as u8),
            Self::LoginCheck(user, password) => format!("login-check\t{user}\t{}\n", password.reveal().replace('\n', "")),
            Self::LoginLeft => "login-left\n".into(),
            Self::Setup(s) => s.to_line(),
            Self::Launcher(open) => format!("launcher\t{}\n", *open as u8),
        }
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let (kind, rest) = line.split_once('\t').unwrap_or((line, ""));
        match kind {
            "shows-menu" => Some(Self::ShowsMenu),
            "hide" => Some(Self::Hide(rest.into())),
            "show" => Some(Self::Show(rest.into())),
            "copy" => Some(Self::Copy(rest.into())),
            "curtain" => Curtain::ALL.iter().find(|a| a.1 == rest).map(|a| Self::Curtain(a.0)),
            "launcher" => Some(Self::Launcher(rest == "1")),
            "may-log-out" => Some(Self::MayLogOut(rest == "1")),
            "login-check" => rest.split_once('\t').map(|(user, password)| Self::LoginCheck(user.into(), Secret::new(password.into()))),
            "login-left" => Some(Self::LoginLeft),
            "setup" => Setup::from_fields(rest).map(Self::Setup),
            "shape" => {
                let (layer, shape) = rest.split_once('\t')?;
                Some(Self::Shape(layer.into(), Shape::parse(shape)?))
            }
            _ => None,
        }
    }
}

/// $XDG_RUNTIME_DIR/seonos-<WAYLAND_DISPLAY>.sock
pub fn socket_path() -> PathBuf {
    socket_path_for(&std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into()))
}

pub fn socket_path_for(wayland_display: &str) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
    PathBuf::from(dir).join(format!("seonos-{wayland_display}.sock"))
}

/// 포커스된 창. 창이 없으면 Default (빈 값)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub app_id: String,
    pub title: String,
    /// 앱이 메뉴를 내보낸 경우 D-Bus 주소
    pub menu: Option<MenuAddress>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuAddress {
    pub kind: MenuKind,
    pub service: String,
    pub path: String,
    /// GTK 만: 메뉴 항목 동작(org.gtk.Actions)이 있는 곳. "app." 동작 / "win." 동작
    pub app_path: String,
    pub window_path: String,
}

/// 앱 메뉴를 내보내는 방식
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuKind {
    /// com.canonical.dbusmenu (KDE/Qt). 주소는 KDE appmenu 프로토콜로 받음
    Dbusmenu,
    /// org.gtk.Menus (GTK3/4). 주소는 gtk_shell1 프로토콜로 받음
    Gtk,
}

impl Focus {
    pub fn to_line(&self) -> String {
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let empty = MenuAddress { kind: MenuKind::Dbusmenu, service: String::new(), path: String::new(), app_path: String::new(), window_path: String::new() };
        let m = self.menu.as_ref().unwrap_or(&empty);
        let kind = match (&self.menu, m.kind) {
            (None, _) => "",
            (_, MenuKind::Gtk) => "gtk",
            (_, MenuKind::Dbusmenu) => "dbusmenu",
        };
        let fields = [&self.app_id, &self.title, kind, &m.service, &m.path, &m.app_path, &m.window_path].map(clean);
        format!("focus\t{}\n", fields.join("\t"))
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let mut f = line.trim_end_matches('\n').split('\t');
        if f.next()? != "focus" {
            return None;
        }
        let (app_id, title, kind, service, path) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
        let (app_path, window_path) = (f.next().unwrap_or_default(), f.next().unwrap_or_default());
        let kind = if kind == "gtk" { MenuKind::Gtk } else { MenuKind::Dbusmenu };
        let menu = (!service.is_empty())
            .then(|| MenuAddress { kind, service: service.into(), path: path.into(), app_path: app_path.into(), window_path: window_path.into() });
        Some(Focus { app_id: app_id.into(), title: title.into(), menu })
    }
}

#[test]
fn roundtrip() {
    let f = Focus {
        app_id: "org.kde.kate".into(),
        title: "a\tb".into(),
        menu: Some(MenuAddress {
            kind: MenuKind::Gtk,
            service: ":1.42".into(),
            path: "/org/app/menus/menubar".into(),
            app_path: "/org/app".into(),
            window_path: "/org/app/window/1".into(),
        }),
    };
    let back = Focus::from_line(&f.to_line()).unwrap();
    assert_eq!(back.title, "a b");
    assert_eq!(back.menu, f.menu);
    assert_eq!(Focus::from_line(&Focus::default().to_line()), Some(Focus::default()));
}

#[test]
fn requests() {
    let shape = Shape {
        input: vec![Rect::new(0.0, 60.5, 410.0, 70.0)],
        plates: vec![Plate { rect: Rect::new(1.0, 2.0, 3.25, 4.0), radius: 20.0, shade: Shade::Dock, lift: 0.5, alpha: 0.25 }],
    };
    for r in [Request::ShowsMenu, Request::Shape("seon-dock".into(), shape), Request::Shape("a".into(), Shape::default()), Request::Hide("b".into()), Request::Launcher(true), Request::Copy("1536".into()), Request::Curtain(Curtain::Off), Request::Curtain(Curtain::LogOut), Request::LoginLeft, Request::LoginCheck("seon".into(), Secret::new("a\tb 비밀".into()))] {
        assert_eq!(Request::from_line(r.to_line().trim_end_matches('\n')), Some(r));
    }
    assert_eq!(Request::from_line("shape\ta\t1,2\tx"), None);
    assert_eq!(Event::from_line(&launcher_line(true, 768.5)), Some(Event::Launcher { open: true, room: 768.5 }));
    assert_eq!(Event::from_line(LOG_OUT), Some(Event::LogOut));
    for g in [Greeting::Who(vec![Person { user: "seon".into(), name: "추 선".into() }]), Greeting::Appear, Greeting::Refused(Refused::TooMany), Greeting::Leave] {
        assert_eq!(Event::from_line(&g.to_line()), Some(Event::Login(g)));
    }
    for s in [Setup::Appear, Setup::Desktop, Setup::Dock { tag: "46%".into(), progress: Some(0.46) }, Setup::Dock { tag: "".into(), progress: None }, Setup::Show, Setup::Hide, Setup::End { restart: true }, Setup::End { restart: false }] {
        let line = s.to_line();
        assert_eq!(Event::from_line(&line), Some(Event::Setup(s.clone())));
        assert_eq!(Request::from_line(line.trim_end_matches('\n')), Some(Request::Setup(s)));
    }
    let ids = vec!["foot".to_string(), "firefox".into()];
    assert_eq!(Event::from_line(&windows_line(&ids)), Some(Event::Windows(ids)));
    assert_eq!(Event::from_line(&windows_line(&[])), Some(Event::Windows(vec![])));
}
