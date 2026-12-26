//! 마우스 포인터 25개 (`icons/cursors/*.svg`). 먹색에 흰 테두리라 밝은 화면과 어두운 화면에서 한 벌로 쓴다.
//!
//! 이름은 CSS `cursor` 값과 같다. 그림은 32칸이고 클릭 지점(`hot`)도 32칸 기준. 화면에 나오는 크기는 `SIZE`.
//! 포인터 추가 = svg 파일 하나 + 아래 표에 한 줄.

/// 그림 한 변의 칸 수
pub const GRID: f64 = 32.0;
/// 화면에서의 크기 (논리 픽셀)
pub const SIZE: f64 = 28.0;
/// 도는 포인터가 한 바퀴 도는 시간 (ms)
pub const TURN: u64 = 800;

#[derive(Debug)]
pub struct Cursor {
    pub name: &'static str,
    /// 같은 그림을 쓰는 다른 이름
    pub also: &'static [&'static str],
    pub svg: &'static str,
    /// 클릭 지점
    pub hot: (f64, f64),
    /// 도는 부분(`id="spin"`)의 중심
    pub spin: Option<(f64, f64)>,
}

impl Cursor {
    /// turn = 0~1 바퀴 돈 모습
    pub fn turned(&self, turn: f64) -> String {
        match self.spin {
            Some((x, y)) => self.svg.replace(&format!("rotate(0 {x} {y})"), &format!("rotate({} {x} {y})", turn * 360.0)),
            None => self.svg.to_owned(),
        }
    }
}

/// 이름으로 찾기. 모르는 이름은 기본 화살표
pub fn find(name: &str) -> &'static Cursor {
    ALL.iter().find(|c| c.name == name || c.also.contains(&name)).unwrap_or(&ALL[0])
}

macro_rules! cursors {
    ($($name:literal $hot:expr, $also:expr $(, spin $spin:expr)?;)*) => {
        pub const ALL: &[Cursor] = &[$(Cursor {
            name: $name,
            also: &$also,
            svg: include_str!(concat!("../cursors/", $name, ".svg")),
            hot: $hot,
            spin: cursors!(@spin $($spin)?),
        }),*];
    };
    (@spin) => { None };
    (@spin $s:expr) => { Some($s) };
}

const ARROW: (f64, f64) = (5.0, 5.0);
const CENTER: (f64, f64) = (16.0, 16.0);

cursors! {
    "default" ARROW, ["left_ptr"];
    "pointer" (13.0, 5.0), ["hand2"];
    "text" CENTER, ["xterm", "ibeam"];
    "vertical-text" CENTER, [];
    "wait" CENTER, ["watch"], spin CENTER;
    "progress" ARROW, [], spin (23.5, 23.5);
    "grab" CENTER, [];
    "grabbing" CENTER, [];
    "move" CENTER, ["all-scroll", "all-resize"];
    "ew-resize" CENTER, ["e-resize", "w-resize"];
    "ns-resize" CENTER, ["n-resize", "s-resize"];
    "nwse-resize" CENTER, ["nw-resize", "se-resize"];
    "nesw-resize" CENTER, ["ne-resize", "sw-resize"];
    "col-resize" CENTER, [];
    "row-resize" CENTER, [];
    "crosshair" CENTER, [];
    "cell" CENTER, [];
    "not-allowed" CENTER, [];
    "copy" ARROW, ["dnd-ask"];
    "alias" ARROW, [];
    "no-drop" ARROW, [];
    "context-menu" ARROW, [];
    "help" ARROW, [];
    "zoom-in" (13.0, 13.0), [];
    "zoom-out" (13.0, 13.0), [];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_any_name() {
        assert_eq!(find("w-resize").name, "ew-resize");
        assert_eq!(find("watch").name, "wait");
        assert_eq!(find("no-such-cursor").name, "default");
    }

    #[test]
    fn spinning_part_turns() {
        for c in ALL {
            assert_eq!(c.turned(0.25) != c.svg, c.spin.is_some(), "{}", c.name);
        }
    }
}
