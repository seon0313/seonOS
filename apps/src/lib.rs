//! 앱 목록과 아이콘. 독, 런처, 확인 창이 같은 앱을 같은 그림으로 보여주기 위해 함께 쓴다.
//!
//!   pinned.rs    - 독에 고정된 앱          ← 독에 앱 추가는 여기
//!   own.rs       - 흔한 앱에 쓰는 seonOS 그림
//!   installed.rs - 설치된 앱 (.desktop)
//!   icons.rs     - 어떤 앱이든 독과 같은 판 모양의 아이콘으로
//!   tile.rs      - 그 판
//!   running.rs   - 열려 있는 창 → 앱

pub mod icons;
pub mod installed;
pub mod own;
pub mod pinned;
pub mod running;
pub mod tile;

pub use icons::{Painter, Picture};
pub use installed::Item;
pub use pinned::{App, Icon, APPS};
