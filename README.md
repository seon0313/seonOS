# seonOS

[Smithay](https://github.com/Smithay/smithay) 기반의 Rust Wayland 데스크탑 환경.

## 구조

컴포지터는 "창 그리기 + 입력 전달 + 정책"만 담당하고,
바 · 독 · 런처 같은 셸 UI는 **별도 프로그램**(layer-shell 클라이언트)으로 만든다.
(GNOME Shell처럼 전부 컴포지터에 넣는 방식보다 단순하고 하나가 죽어도 전체가 죽지 않는다.)

```
seonOS/
├── Cargo.toml              워크스페이스
├── anim/                   공용 애니메이션 (컴포지터·바·독·런처 모두 사용)
├── ipc/                    컴포지터 → 패널 이벤트 형식 (포커스된 앱)
├── panel/src/              상단 패널 (layer-shell 클라이언트, iced)
│   ├── main.rs             왼쪽 모듈 | 빈 공간 | 오른쪽 모듈, IPC 수신
│   ├── dbusmenu.rs         앱이 내보낸 메뉴 읽기 (D-Bus)
│   └── modules/            ← 패널 요소 하나 = 파일 하나
│       ├── mod.rs          Module trait + 왼쪽/오른쪽 목록
│       ├── logo.rs         OS 로고 (assets/logo.svg)
│       ├── app_name.rs     포커스된 앱 이름 (항상 표시)
│       ├── app_menu.rs     앱 메뉴: 파일 편집 보기 ... (앱이 내보낼 때만)
│       ├── wifi.rs  battery.rs  clock.rs
├── dock/src/               하단 독 (layer-shell 클라이언트, iced)
│   ├── main.rs
│   └── apps.rs             ← 독에 고정할 앱 목록
└── compositor/src/
    ├── main.rs             진입점, 이벤트 루프
    ├── state.rs            전역 상태 Seon, 프로그램 실행(spawn)
    ├── keybinds.rs         단축키 테이블        ← 단축키 추가는 여기
    ├── input.rs            키보드/마우스 → 단축키 or 앱으로 전달
    ├── backend/
    │   └── winit.rs        기존 데스크탑 위 창으로 실행 (개발용)
    ├── ipc.rs              패널에 포커스 변경 알림 (유닉스 소켓)
    ├── handlers/           Wayland 프로토콜 (프로토콜 하나 = 파일 하나)
    │   ├── mod.rs          seat, 클립보드, output
    │   ├── compositor.rs   표면 커밋
    │   ├── xdg_shell.rs    일반 앱 창
    │   ├── layer_shell.rs  바/독/런처용 표면
    │   └── appmenu.rs      앱 메뉴의 D-Bus 주소 받기
    └── wm/                 윈도우 관리 정책    ← 창 배치/포커스/타일링은 여기
        ├── mod.rs
        └── move_grab.rs    창 드래그 이동
```

## 패널 모듈 추가하기

`panel/src/modules/` 에 파일을 하나 만들고 `Module` 구현:

```rust
pub struct Volume { level: u8 }

impl Module for Volume {
    fn tick(&mut self) { /* 1초마다: 상태 읽기 */ }
    // fn update(&mut self, msg: &Message) -> Task<Message>  ← Focus 등 이벤트가 필요하면
    fn view(&self) -> Option<Element<'_, Message>> {
        Some(text(format!("음량 {}%", self.level)).size(13).into())
    }
}
```

그리고 `modules/mod.rs` 의 `left()` 또는 `right()` 목록에 한 줄 추가.

## 앱 메뉴 (전역 메뉴) 동작 방식

```
앱 ──(Wayland: org_kde_kwin_appmenu)──▶ 컴포지터: "내 메뉴는 D-Bus :1.42 /MenuBar/1 에 있음"
컴포지터 ──(유닉스 소켓, seon-ipc)──▶ 패널: 포커스 = app_id, 제목, 메뉴 주소
패널 ──(D-Bus: com.canonical.dbusmenu GetLayout)──▶ 앱: 파일, 편집, 보기 ...
```

- 앱 이름: `<app_id>.desktop` 의 `Name[ko]` / `Name`. 메뉴가 없어도 항상 표시
- 메뉴: 앱이 내보낼 때만 표시. KDE/Qt 앱이 이 방식 사용 (KDE 플랫폼 테마가 있어야 내보냄)
- GTK 앱은 다른 방식(`gtk_shell1` 프로토콜 + `org.gtk.Menus`). 아직 미구현. 대부분의 GNOME 앱은 메뉴바 자체가 없음
- TODO: 메뉴 클릭 시 드롭다운 (`GetLayout` 으로 하위 항목 읽고, 선택 시 `Event(id, "clicked")`)

## 독 앱 추가하기

`dock/src/apps.rs` 의 `APPS` 에 한 줄 추가. 아이콘은 테마 이름(예: `firefox`)으로 찾고, 없으면 첫 글자로 표시.

## 애니메이션 (`anim/`)

모든 UI가 같은 곡선과 속도를 쓰도록 하나로 모아둔 크레이트. 튕김/오버슈트 없음.

| 프리셋 | 길이 | 곡선 | 용도 |
|--------|------|------|------|
| `MICRO` | 120ms | Standard | 호버, 버튼 |
| `OPEN` | 220ms | Enter | 창/메뉴 열림 |
| `CLOSE` | 160ms | Exit | 창/메뉴 닫힘 |
| `MOVE` | 260ms | Standard | 창 이동·크기, 타일 재배치 |
| `EMPHASIZED` | 380ms | Emphasized | 워크스페이스 전환, 런처 등장 |

```rust
use seon_anim::{preset, Animation, Spring};

let a = Animation::new(0.0, 1.0, preset::OPEN);   // 시간 고정 트윈
let opacity = a.value(Instant::now());

let mut s = Spring::new(0.0, 300.0);              // 드래그·스크롤처럼 목표가 계속 바뀔 때
s.retarget(500.0, Instant::now());                // 속도 유지하며 이어짐
```

전체 속도 조절은 `anim/src/preset.rs` 한 곳에서.

## 실행

```bash
# 의존성 (Debian/Ubuntu)
sudo apt install libxkbcommon-dev libwayland-dev foot fuzzel

# 기존 데스크탑 안에서 창으로 실행
cargo run -- -c foot
```

| 단축키          | 동작              |
|-----------------|-------------------|
| Super + Space   | 런처 (fuzzel)     |
| Super + Enter   | 터미널 (foot)     |
| Super + Q       | 포커스된 창 닫기  |
| Super + Esc     | 컴포지터 종료     |

> 호스트 데스크탑(GNOME 등)이 Super 키를 먼저 가로챌 수 있다. 그럴 땐 `keybinds.rs` 에서 `mods.logo` 를 `mods.alt` 로 바꿔서 테스트.

## 앞으로 할 것

| 기능 | 위치 | 방법 |
|------|------|------|
| 윈도우 관리 (타일링, 스냅, 워크스페이스) | `wm/` | `place_new_window`, `focus_window` 수정. 워크스페이스는 `Space` 를 여러 개 두거나 창을 unmap/map |
| 창 크기 조절 | `handlers/xdg_shell.rs` | `resize_request` 구현 (Smithay `smallvil` 예제의 `resize_grab.rs` 참고) |
| 창 스타일 (테두리, 둥근 모서리, 그림자) | `backend/` 렌더링 | 서버측 데코레이션(`xdg-decoration` 프로토콜) + `render_output` 에 커스텀 렌더 엘리먼트 추가 |
| 메뉴 드롭다운 | `panel/` | iced_layershell 팝업으로 메뉴 표시. 실제 앱 메뉴를 받으려면 별도 프로토콜 필요 |
| 독: 실행 중 표시, 호버 확대 | `dock/` | `wlr-foreign-toplevel-management` 프로토콜로 열린 창 목록 받기. 호버 확대는 `seon-anim` 사용 |
| 실제 로그인 세션 | `backend/udev.rs` | DRM/KMS + libinput + libseat. Smithay `anvil` 예제의 `udev.rs` 참고 |
| 로그인 화면 | 별도 | greetd + 직접 만든 greeter, 또는 기존 디스플레이 매니저에 `.desktop` 세션 등록 |

## Cmd+Space 런처 만드는 법

이미 컴포지터 쪽은 준비됨: `Super+Space` → `keybinds::LAUNCHER` 실행,
launcher 가 layer-shell 로 뜨면 키보드 포커스를 자동으로 가져가고, 닫히면 이전 창으로 포커스가 돌아온다.

직접 만들 런처(`launcher/` 크레이트)가 할 일:

1. **창 띄우기** — layer-shell 표면 생성
   - `Layer::Overlay`, anchor 없음(가운데), `KeyboardInteractivity::Exclusive`
   - 라이브러리: [`smithay-client-toolkit`](https://crates.io/crates/smithay-client-toolkit) (저수준),
     또는 [`iced`](https://crates.io/crates/iced) + [`iced_layershell`](https://crates.io/crates/iced_layershell) (UI 만들기 쉬움)
2. **앱 목록** — `/usr/share/applications/*.desktop`, `~/.local/share/applications/*.desktop` 파싱
   (`freedesktop-desktop-entry` 크레이트). `Name`, `Exec`, `Icon` 사용
3. **검색** — 입력할 때마다 퍼지 매칭 (`nucleo` 또는 `fuzzy-matcher` 크레이트)
4. **실행** — Enter 시 `Exec` 의 `%u %f` 등 제거 후 `Command::spawn`, 런처는 종료
5. **확장** — 계산기, 파일 검색, 웹 검색 등은 "provider" trait 하나로 추상화해서 추가

다 만들면 `keybinds.rs` 의 `LAUNCHER` 를 `"seon-launcher"` 로 바꾸면 끝.
(매번 새로 실행하는 게 느리면, 런처를 상주시키고 단축키 시 소켓/시그널로 "보여줘" 신호만 보내는 방식으로 바꾼다.)
