//! 프로그램 찾기와 실행 (독, 제어센터).

use std::path::PathBuf;
use std::process::Command;

/// 같은 폴더의 seonOS 프로그램(seon-settings 등) 우선, 그다음 PATH
pub fn find(name: &str) -> Option<PathBuf> {
    let local = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf()));
    let path = std::env::var_os("PATH").unwrap_or_default();
    local.into_iter().chain(std::env::split_paths(&path)).map(|d| d.join(name)).find(|p| p.is_file())
}

/// 후보("이름 인자 …") 중 설치돼 있는 첫 번째 것
pub fn first(candidates: &[&str]) -> Option<Command> {
    candidates.iter().find_map(|c| {
        let mut parts = c.split_whitespace();
        let mut command = Command::new(find(parts.next()?)?);
        command.args(parts);
        Some(command)
    })
}

/// 실행하고 끝날 때 뒷정리한다 (좀비 방지)
pub fn spawn(mut command: Command) {
    match command.spawn() {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => eprintln!("{:?} 실행 실패: {e}", command.get_program()),
    }
}
