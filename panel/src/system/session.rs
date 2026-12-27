//! 잠자기, 재시동, 시스템 종료: logind 에 부탁한다 (루트 권한이 필요 없다).
//!
//! 화면이 다 넘어간 뒤에 꺼지도록, 먼저 "잠깐 기다려 달라"(delay inhibitor)를 걸어 두고 부탁한다.
//! logind 가 받아들이면 그때 끝나는 화면으로 넘어가고, 다 넘어가면 놓아준다. 거절하면 화면은 그대로 있다.

use std::time::Duration;

use iced::futures::StreamExt;
use seon_anim::preset;
use seon_ipc::{client, Curtain, Request, Setup};
use zbus::{zvariant::OwnedFd, Connection, MatchRule, MessageStream};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Sleep,
    Restart,
    Off,
}

/// 안 된 까닭
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// 이 컴퓨터가 못 하거나 logind 가 없다
    Unsupported,
    Denied,
    /// 다른 프로그램이 막고 있거나 이미 진행 중
    Busy,
    /// 받아들였는데 아무 일도 없다
    Late,
    Other,
}

const NAME: &str = "org.freedesktop.login1";
const PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";

/// 받아들인 뒤 이만큼 지나도 그대로면 되돌린다
const PATIENCE: Duration = Duration::from_secs(20);
/// 잠들었다 깨어났다는 소식이 없을 때
const NAP: Duration = Duration::from_secs(8);

impl End {
    fn method(self) -> &'static str {
        match self {
            End::Sleep => "Suspend",
            End::Restart => "Reboot",
            End::Off => "PowerOff",
        }
    }

    fn what(self) -> &'static str {
        if self == End::Sleep { "sleep" } else { "shutdown" }
    }
}

/// 묻기 전에: 할 수 있는 일인가
pub async fn allowed(end: End) -> Result<(), Trouble> {
    if seon_ipc::rehearsing() {
        return Ok(());
    }
    let bus = Connection::system().await.map_err(why)?;
    let reply = bus.call_method(Some(NAME), PATH, Some(MANAGER), format!("Can{}", end.method()).as_str(), &()).await.map_err(why)?;
    match reply.body().deserialize::<String>().map_err(why)?.as_str() {
        "na" => Err(Trouble::Unsupported),
        "no" => Err(Trouble::Denied),
        // yes, 또는 challenge (비밀번호를 물어볼 수 있다)
        _ => Ok(()),
    }
}

/// 설치 앱을 시험하는 동안: 이 컴퓨터는 그대로 두고 화면만 넘어간다
async fn rehearse(end: End) -> Result<(), Trouble> {
    if end != End::Sleep {
        client::send(Request::Setup(Setup::End { restart: end == End::Restart }));
        return Ok(());
    }
    client::send(Request::Curtain(Curtain::Sleep));
    tokio::time::sleep(NAP).await;
    client::send(Request::Curtain(Curtain::None));
    Ok(())
}

/// 잠자기는 깨어나면 끝난다. 재시동과 종료는 잘 되면 끝나지 않는다 (이 프로그램도 꺼진다)
pub async fn run(end: End) -> Result<(), Trouble> {
    if seon_ipc::rehearsing() {
        return rehearse(end).await;
    }
    let done = request(end).await;
    if let Err(e) = done {
        eprintln!("{}: {e:?}", end.method());
    }
    client::send(Request::Curtain(Curtain::None));
    done
}

async fn request(end: End) -> Result<(), Trouble> {
    let bus = Connection::system().await.map_err(why)?;
    let hold = ("Inhibit", &(end.what(), "seonOS", "화면이 넘어가는 중", "delay"));
    // 못 걸어도 부탁은 한다 (화면이 덜 넘어간 채 꺼질 뿐)
    let hold: Option<OwnedFd> = match bus.call_method(Some(NAME), PATH, Some(MANAGER), hold.0, hold.1).await {
        Ok(reply) => reply.body().deserialize().ok(),
        Err(_) => None,
    };
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(NAME).and_then(|b| b.interface(MANAGER)).and_then(|b| b.member("PrepareForSleep")).map_err(why)?.build();
    let mut naps = MessageStream::for_match_rule(rule, &bus, Some(8)).await.map_err(why)?;

    // true = 필요하면 비밀번호를 물어봐도 된다
    bus.call_method(Some(NAME), PATH, Some(MANAGER), end.method(), &(true,)).await.map_err(why)?;
    client::send(Request::Curtain(if end == End::Sleep { Curtain::Sleep } else { Curtain::Off }));
    if seon_ui::motion::enabled() {
        tokio::time::sleep(preset::CURTAIN).await;
    }
    drop(hold);

    if end != End::Sleep {
        tokio::time::sleep(PATIENCE).await;
        return Err(Trouble::Late);
    }
    // 잠든 동안에는 이 시계도 멈춘다
    let awake = async {
        while let Some(signal) = naps.next().await {
            if signal.is_ok_and(|s| s.body().deserialize::<bool>().is_ok_and(|sleeping| !sleeping)) {
                break;
            }
        }
    };
    let _ = tokio::time::timeout(NAP, awake).await;
    Ok(())
}

fn why(e: zbus::Error) -> Trouble {
    let name = match &e {
        zbus::Error::MethodError(name, ..) => name.as_str(),
        zbus::Error::InputOutput(_) | zbus::Error::Address(_) => return Trouble::Unsupported,
        _ => return Trouble::Other,
    };
    match name.rsplit('.').next().unwrap_or_default() {
        "ServiceUnknown" | "NameHasNoOwner" | "UnknownMethod" | "NotSupported" | "SleepVerbNotSupported" => Trouble::Unsupported,
        "AccessDenied" | "InteractiveAuthorizationRequired" | "AuthFailed" => Trouble::Denied,
        "BlockedByInhibitorLock" | "OperationInProgress" => Trouble::Busy,
        _ => Trouble::Other,
    }
}
