//! 셸 UI 쪽 연결. `run` 으로 받기를 시작하고, 아무 데서나 `send` 로 보낸다.
//! 컴포지터가 없거나 끊기면 1초마다 다시 접속하고, 마지막 모양을 다시 알려준다.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::time::Duration;

use crate::{Event, Request, Shape};

#[derive(Default)]
struct Link {
    stream: Option<UnixStream>,
    /// 마지막으로 알린 모양 (같으면 다시 안 보냄)
    shapes: Option<HashMap<String, Shape>>,
}

static LINK: Mutex<Link> = Mutex::new(Link { stream: None, shapes: None });

/// 접속해서 이벤트를 받을 때마다 `event` 를 부른다 (따로 도는 스레드). `hello` = 접속하자마자 보낼 것.
/// `event` 가 false 를 돌려주면 끝낸다
pub fn run(hello: Vec<Request>, mut event: impl FnMut(Event) -> bool + Send + 'static) {
    std::thread::spawn(move || loop {
        if let Ok(stream) = UnixStream::connect(crate::socket_path()) {
            if let Ok(reader) = stream.try_clone() {
                {
                    let mut link = LINK.lock().unwrap();
                    link.stream = Some(stream);
                    let shapes = link.shapes.iter().flatten().map(|(l, s)| Request::Shape(l.clone(), s.clone()));
                    let lines: String = hello.iter().cloned().chain(shapes).map(|r| r.to_line()).collect();
                    write(&mut link, &lines);
                }
                for line in BufReader::new(reader).lines().map_while(Result::ok) {
                    if Event::from_line(&line).is_some_and(|e| !event(e)) {
                        return;
                    }
                }
                LINK.lock().unwrap().stream = None;
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}

pub fn send(request: Request) {
    let mut line = request.to_line();
    write(&mut LINK.lock().unwrap(), &line);
    // 비밀번호가 들어 있었을 수도 있다
    seon_login::secret::wipe(unsafe { line.as_bytes_mut() });
}

/// 레이어의 모양이 바뀌었으면 알린다. 화면을 그리기 직전에 부르면 그 프레임과 함께 바뀐다
pub fn set_shape(layer: &str, shape: Shape) {
    let mut link = LINK.lock().unwrap();
    let shapes = link.shapes.get_or_insert_with(HashMap::new);
    if shapes.get(layer) == Some(&shape) {
        return;
    }
    shapes.insert(layer.into(), shape.clone());
    write(&mut link, &Request::Shape(layer.into(), shape).to_line());
}

fn write(link: &mut Link, lines: &str) {
    if link.stream.as_mut().is_some_and(|s| s.write_all(lines.as_bytes()).is_err()) {
        link.stream = None;
    }
}
