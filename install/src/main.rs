//! 루트로 도는 쪽. 쓰는 법과 약속은 lib.rs.

use std::io::Write;

use seon_install::{disks, live, run, serve, wipe, Plan};

fn main() {
    let failed = match std::env::args().nth(1).as_deref() {
        Some("serve") => serve::serve(),
        Some("disks") => disks::list().map(|d| println!("{}", serde_json::to_string(&d).unwrap())),
        Some("run") => install(),
        _ => Err("사용법: seon-install serve | disks | run (계획은 표준 입력에 JSON 한 줄)".into()),
    };
    if let Err(e) = failed {
        eprintln!("seon-install: {e}");
        std::process::exit(1);
    }
}

fn install() -> Result<(), String> {
    live::find()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
    let plan: Result<Plan, _> = serde_json::from_str(&line);
    // Safety: 0 은 올바른 UTF-8. 비밀번호가 들어 있다
    wipe(unsafe { line.as_bytes_mut() });
    let plan = plan.map_err(|e| format!("계획을 읽지 못했다: {e}"))?;
    // 화면이 끝나도 설치는 끝까지 간다: 반쯤 쓴 디스크보다 낫다
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    let mut good = false;
    run::run(&plan, &mut |news| {
        good = matches!(news, seon_install::News::Done(true));
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{}", serde_json::to_string(&news).unwrap());
        let _ = out.flush();
    });
    good.then_some(()).ok_or_else(|| "설치하지 못했다".into())
}
