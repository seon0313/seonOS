//! 용도별 길이 + 곡선. 시스템 전체 애니메이션 속도를 여기서 한 번에 조절한다.

use std::time::Duration;

use crate::Curve;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub duration: Duration,
    pub curve: Curve,
}

/// 늦춰서 시작할 때도 이것으로 적는다 (전체 속도를 바꾸면 함께 바뀌게)
pub const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// 호버, 버튼 눌림 같은 작은 반응
pub const MICRO: Preset = Preset { duration: ms(120), curve: Curve::Standard };
/// 창, 팝업, 메뉴가 나타남
pub const OPEN: Preset = Preset { duration: ms(220), curve: Curve::Enter };
/// 창, 팝업, 메뉴가 사라짐 (여는 것보다 짧게)
pub const CLOSE: Preset = Preset { duration: ms(160), curve: Curve::Exit };
/// 창 이동, 크기 변경, 타일 재배치
pub const MOVE: Preset = Preset { duration: ms(260), curve: Curve::Standard };
/// 워크스페이스 전환, 런처(Cmd+Space) 등장
pub const EMPHASIZED: Preset = Preset { duration: ms(380), curve: Curve::Emphasized };
/// 화면 전체의 분위기가 바뀜 (배경 그림, 색 모드). 배경과 부품이 함께 넘어가도록 모두 이것을 쓴다
pub const SCENE: Preset = Preset { duration: ms(420), curve: Curve::Standard };
/// 끝나는 화면(재시동, 종료, 로그아웃)이 다 넘어가고 잠깐 머무는 데까지. 이만큼 기다렸다가 정말 끝낸다
pub const CURTAIN: Duration = ms(760);
