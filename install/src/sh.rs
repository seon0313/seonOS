//! 바깥 프로그램 부르기. 실패하면 그 프로그램이 한 말을 그대로 돌려준다.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

pub fn command(program: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    // 읽을 말이 번역되지 않게
    c.args(args).env("LC_ALL", "C.UTF-8");
    c
}

fn line(program: &str, args: &[&str]) -> String {
    std::iter::once(program).chain(args.iter().copied()).collect::<Vec<_>>().join(" ")
}

/// 출력을 받는다
pub fn read(program: &str, args: &[&str]) -> Result<String, String> {
    feed(program, args, "")
}

/// 표준 입력에 넣고 출력을 받는다. 넣은 것은 오류에도 적지 않는다 (비밀번호일 수 있다)
pub fn feed(program: &str, args: &[&str], input: &str) -> Result<String, String> {
    let shown = line(program, args);
    let mut child = command(program, args)
        .stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{shown}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes()).map_err(|e| format!("{shown}: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("{shown}: {e}"))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_owned();
    if !out.status.success() {
        let said = if out.stderr.is_empty() { text(&out.stdout) } else { text(&out.stderr) };
        return Err(format!("{shown}: {} {said}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 오래 걸리는 것: 나오는 줄마다 `each` 를 부른다 (표준 출력과 오류 모두)
pub fn follow(program: &str, args: &[&str], mut each: impl FnMut(&str)) -> Result<(), String> {
    let shown = line(program, args);
    let (read, write) = std::io::pipe().map_err(|e| e.to_string())?;
    let mut c = command(program, args);
    c.stdin(Stdio::null()).stdout(write.try_clone().map_err(|e| e.to_string())?).stderr(write);
    let mut child = c.spawn().map_err(|e| format!("{shown}: {e}"))?;
    drop(c); // 우리가 쓰는 쪽을 쥐고 있으면 끝을 알 수 없다
    let mut last = String::new();
    for l in BufReader::new(read).split(b'\n').map_while(Result::ok) {
        let l = String::from_utf8_lossy(&l).trim().to_owned();
        if !l.is_empty() {
            each(&l);
            last = l;
        }
    }
    let status = child.wait().map_err(|e| format!("{shown}: {e}"))?;
    status.success().then_some(()).ok_or_else(|| format!("{shown}: {status} {last}"))
}
