//! 진짜 실행부: 다른 프로그램(`SEONOS_INSTALLER` 의 명령)에 표준 입력으로 시키고 표준 출력으로 듣는다.
//! 권한이 필요한 일은 모두 그 프로그램의 몫이다. 이 앱은 보통 사용자로 돈다.
//!
//! 한 줄 = 말 하나, 필드는 탭으로 구분 (seon-ipc 와 같은 규칙). 모르는 줄은 버린다. 크기는 바이트.
//!
//! 화면 → 실행부:
//! ```text
//! networks
//! join <TAB> 이름 <TAB> 비밀번호            (비밀번호가 없는 네트워크면 빈 칸)
//! disks
//! set <TAB> 열쇠 <TAB> 값                    (install 앞에 한 줄씩)
//!     disk 디스크 id | way erase, free | name | user | password | host | timezone Asia/Seoul
//!     mode dark, light | wallpaper flute … | scale 1.25 | buttons left, right
//! install
//! restart | off
//! ```
//! 실행부 → 화면:
//! ```text
//! network <TAB> 이름 <TAB> 세기 0~3 <TAB> 자물쇠 0,1      networks-end
//! joined <TAB> 이름 | not-joined
//! disk <TAB> id <TAB> 보일 이름 <TAB> 연결 방식 <TAB> 크기 <TAB> 설치할 수 있나 0,1
//! part <TAB> 디스크 id <TAB> 보일 이름 <TAB> 크기 <TAB> system | windows | data | free | seonos      disks-end
//! progress <TAB> 퍼센트 <TAB> disk | files | boot | settings
//! log <TAB> 줄
//! done | failed <TAB> 디스크에 있던 것이 이미 지워졌나 0,1
//! ```
//! 설치하는 중에 이 프로그램이 끝나면 실패한 것으로 친다. 비밀번호는 표준 입력으로만 간다 (명령줄, 로그에 남지 않게).

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use iced::futures::channel::mpsc::UnboundedSender;
use seon_config::{ButtonSide, Mode};
use seon_login::secret::wipe;

use super::{Disk, Engine, Kind, Network, News, Order, Part, Phase, Plan, Way};

pub struct External {
    child: Option<(Child, ChildStdin)>,
    news: UnboundedSender<News>,
    installing: Arc<AtomicBool>,
}

impl External {
    pub fn start(command: &str, news: UnboundedSender<News>) -> Self {
        let installing = Arc::new(AtomicBool::new(false));
        let child = launch(command, news.clone(), installing.clone());
        if let Err(e) = &child {
            eprintln!("{command}: {e}");
        }
        Self { child: child.ok(), news, installing }
    }
}

fn launch(command: &str, news: UnboundedSender<News>, installing: Arc<AtomicBool>) -> std::io::Result<(Child, ChildStdin)> {
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or_default();
    let mut child = Command::new(program).args(words).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let (input, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
    std::thread::spawn(move || {
        let mut listener = Listener::default();
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Some(said) = listener.hear(&line) {
                if matches!(said, News::Done | News::Failed { .. }) {
                    installing.store(false, Ordering::Relaxed);
                }
                if news.unbounded_send(said).is_err() {
                    return;
                }
            }
        }
        if installing.swap(false, Ordering::Relaxed) {
            let _ = news.unbounded_send(News::Log("installer exited".into()));
            // 어디까지 했는지 모르면 지워진 것으로 알린다
            let _ = news.unbounded_send(News::Failed { erased: true });
        }
    });
    Ok((child, input))
}

impl Engine for External {
    fn order(&mut self, order: Order) {
        let install = matches!(order, Order::Install(_));
        if install && self.installing.swap(true, Ordering::Relaxed) {
            return;
        }
        let mut lines = to_lines(&order);
        let sent = self.child.as_mut().is_some_and(|(_, input)| input.write_all(lines.as_bytes()).and_then(|_| input.flush()).is_ok());
        // 비밀번호가 들어 있었을 수도 있다. Safety: 0 은 올바른 UTF-8
        wipe(unsafe { lines.as_bytes_mut() });
        if !sent {
            self.installing.store(false, Ordering::Relaxed);
            let news = match order {
                Order::Install(_) => News::Failed { erased: false },
                Order::Join(..) => News::NotJoined,
                Order::Disks => News::Disks(vec![]),
                _ => return,
            };
            let _ = self.news.unbounded_send(News::Log("installer is not running".into()));
            let _ = self.news.unbounded_send(news);
        }
    }
}

impl Drop for External {
    fn drop(&mut self) {
        // 입력이 닫히면 스스로 끝난다. 설치하는 중에 이 앱이 죽어도 도중에 끊지 않는다
        if let Some((mut child, input)) = self.child.take() {
            drop(input);
            std::thread::spawn(move || child.wait());
        }
    }
}

fn to_lines(order: &Order) -> String {
    let clean = |s: &str| s.replace(['\t', '\n'], " ");
    match order {
        Order::Networks => "networks\n".into(),
        Order::Join(name, password) => format!("join\t{}\t{}\n", clean(name), password.reveal().replace(['\t', '\n'], "")),
        Order::Disks => "disks\n".into(),
        Order::Restart => "restart\n".into(),
        Order::Off => "off\n".into(),
        Order::Install(plan) => {
            let Plan { disk, way, name, user, password, host, timezone, mode, wallpaper, scale, buttons } = &**plan;
            let scale = scale.to_string();
            let fields: [(&str, &str); 11] = [
                ("disk", disk),
                ("way", if *way == Way::Erase { "erase" } else { "free" }),
                ("name", name),
                ("user", user),
                ("password", password.reveal()),
                ("host", host),
                ("timezone", timezone),
                ("mode", if *mode == Mode::Light { "light" } else { "dark" }),
                ("wallpaper", wallpaper.id()),
                ("scale", &scale),
                ("buttons", if *buttons == ButtonSide::Right { "right" } else { "left" }),
            ];
            // 늘어나며 옮겨 다니지 않게 (비밀번호의 사본이 남는다)
            let mut out = String::with_capacity(fields.iter().map(|(k, v)| k.len() + v.len() + 6).sum::<usize>() + 16);
            for (key, value) in fields {
                out.push_str("set\t");
                out.push_str(key);
                out.push('\t');
                out.extend(value.chars().filter(|c| !matches!(c, '\t' | '\n')));
                out.push('\n');
            }
            out + "install\n"
        }
    }
}

/// 여러 줄로 오는 목록을 모은다
#[derive(Default)]
struct Listener {
    networks: Vec<Network>,
    disks: Vec<Disk>,
}

impl Listener {
    fn hear(&mut self, line: &str) -> Option<News> {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields[..] {
            ["network", name, level, locked] => self.networks.push(Network { name: name.into(), level: level.parse().unwrap_or(0).min(3), locked: locked == "1" }),
            ["networks-end"] => return Some(News::Networks(std::mem::take(&mut self.networks))),
            ["joined", name] => return Some(News::Joined(name.into())),
            ["not-joined"] => return Some(News::NotJoined),
            ["disk", id, name, bus, bytes, usable] => {
                self.disks.push(Disk { id: id.into(), name: name.into(), bus: bus.into(), bytes: bytes.parse().ok()?, parts: vec![], usable: usable == "1" })
            }
            ["part", disk, name, bytes, kind] => {
                let kind = match kind {
                    "windows" => Kind::Windows,
                    "data" => Kind::Data,
                    "free" => Kind::Free,
                    "seonos" => Kind::SeonOs,
                    _ => Kind::System,
                };
                let part = Part { name: name.into(), bytes: bytes.parse().ok()?, kind };
                self.disks.iter_mut().find(|d| d.id == disk)?.parts.push(part);
            }
            ["disks-end"] => return Some(News::Disks(std::mem::take(&mut self.disks))),
            ["progress", percent, phase] => {
                let phase = match phase {
                    "disk" => Phase::Disk,
                    "boot" => Phase::Boot,
                    "settings" => Phase::Settings,
                    _ => Phase::Files,
                };
                return percent.parse().ok().filter(|p: &f32| p.is_finite()).map(|p| News::Progress { percent: p.clamp(0.0, 100.0), phase });
            }
            ["log", ..] => return Some(News::Log(line["log\t".len()..].into())),
            ["done"] => return Some(News::Done),
            ["failed", erased] => return Some(News::Failed { erased: erased == "1" }),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seon_config::Wallpaper;
    use seon_login::Secret;

    #[test]
    fn lists() {
        let mut l = Listener::default();
        assert_eq!(l.hear("disk\t/dev/sda\t내장 디스크 1\tSATA\t500\t1"), None);
        assert_eq!(l.hear("part\t/dev/sda\t자료\t400\tdata"), None);
        assert_eq!(l.hear("part\t/dev/sdz\t없는 디스크\t400\tdata"), None);
        let Some(News::Disks(disks)) = l.hear("disks-end") else { panic!() };
        assert_eq!((disks.len(), disks[0].parts.len(), disks[0].usable), (1, 1, true));
        assert_eq!(l.hear("disks-end"), Some(News::Disks(vec![])));
        l.hear("network\t우리집\t9\t1");
        assert_eq!(l.hear("networks-end"), Some(News::Networks(vec![Network { name: "우리집".into(), level: 3, locked: true }])));
        assert_eq!(l.hear("progress\t46.5\tfiles"), Some(News::Progress { percent: 46.5, phase: Phase::Files }));
        assert_eq!(l.hear("progress\tNaN\tfiles"), None);
        assert_eq!(l.hear("log\ta\tb"), Some(News::Log("a\tb".into())));
        assert_eq!(l.hear("???"), None);
    }

    #[test]
    fn plan() {
        let plan = Plan {
            disk: "/dev/sda".into(),
            way: Way::Free,
            name: "추 선\t".into(),
            user: "seon".into(),
            password: Secret::new("a\nb".into()),
            host: "seonos".into(),
            timezone: "Asia/Seoul".into(),
            mode: Mode::Light,
            wallpaper: Wallpaper::Sea,
            scale: 1.25,
            buttons: ButtonSide::Right,
        };
        let lines = to_lines(&Order::Install(Box::new(plan)));
        assert!(lines.starts_with("set\tdisk\t/dev/sda\nset\tway\tfree\nset\tname\t추 선\n"));
        // 줄을 바꿔 다른 명령을 끼워 넣을 수 없다
        assert!(lines.contains("set\tpassword\tab\n") && lines.ends_with("set\tbuttons\tright\ninstall\n"));
        assert_eq!(lines.lines().count(), 12);
    }

    /// 진짜 프로그램처럼 줄을 주고받는다
    #[test]
    fn talks_to_a_program() {
        use iced::futures::{executor::block_on, StreamExt};
        let script = std::env::temp_dir().join(format!("seon-installer-{}.sh", std::process::id()));
        std::fs::write(&script, "while read -r line; do case \"$line\" in networks) printf 'network\\t집\\t2\\t0\\nnetworks-end\\n';; install) printf 'progress\\t10\\tdisk\\n'; exit 1;; esac; done\n").unwrap();
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
        let mut engine = External::start(&format!("sh {}", script.display()), tx);
        engine.order(Order::Networks);
        assert!(matches!(block_on(rx.next()), Some(News::Networks(n)) if n.len() == 1));
        let plan = Plan { disk: "x".into(), way: Way::Erase, name: "".into(), user: "".into(), password: Secret::default(), host: "".into(), timezone: "".into(), mode: Mode::Dark, wallpaper: Wallpaper::Flute, scale: 1.0, buttons: ButtonSide::Left };
        engine.order(Order::Install(Box::new(plan)));
        // 도중에 끝나면 실패한 것
        let rest: Vec<News> = (0..3).filter_map(|_| block_on(rx.next())).collect();
        assert!(matches!(rest[..], [News::Progress { .. }, News::Log(_), News::Failed { erased: true }]), "{rest:?}");
        std::fs::remove_file(script).unwrap();
    }
}
