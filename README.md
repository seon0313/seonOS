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
├── config/                 시스템 설정 파일 읽기/쓰기 (색 모드, 블러, 애니메이션, 배율, 창 버튼 위치)
├── theme/                  공용 디자인 값 (어두움/밝음 팔레트, 모서리, 크기, 초타원 모양) — design/tokens.css 를 코드로
├── ui/                     공용 UI 부품 (iced) — design/components.css 를 위젯으로, 애니메이션 포함
│   └── examples/gallery.rs 부품 모음 (스타일 시트와 비교용)
├── design/                 디자인 예제 (HTML → 이미지). 여기서 정하고 theme/ 에 옮긴다
├── icons/                  공용 아이콘 (Wi-Fi, 배터리 0~100, 창 버튼 글리프) — 모두 같은 디자인 규칙
├── ipc/                    컴포지터 → 패널 이벤트 형식 (포커스된 앱)
├── settings/src/           설정 앱 (iced + seon-ui): 왼쪽 섹션 목록 + 오른쪽 카드들
│   ├── ui.rs               설정 앱만 쓰는 부품 (사이드바, 목록 항목)
│   └── sections/           ← 설정 섹션 하나 = 파일 하나 (모양, 창, 디스플레이)
├── panel/src/              상단 패널 (layer-shell 클라이언트, iced)
│   ├── main.rs             왼쪽 모듈 | 빈 공간 | 상태 알약 | 시계, IPC 수신, 페이드 관리
│   ├── ui.rs               모듈 공용 그리기 도구 (글꼴, 색, 페이드, 알약)
│   ├── dropdown.rs         앱 메뉴 펼침 (레이어 표면 "seon-menu")
│   ├── menus/              앱이 내보낸 메뉴 읽기·실행: dbusmenu.rs (Qt/KDE), gtk.rs (GTK)
│   ├── examples/fake_menu.rs  메뉴 시험용 가짜 앱
│   └── modules/            ← 패널 요소 하나 = 파일 하나
│       ├── mod.rs          Module trait + 왼쪽/오른쪽 목록
│       ├── logo.rs         OS 로고 (assets/logo.svg)
│       ├── app_name.rs     포커스된 앱 이름 (항상 표시)
│       ├── app_menu.rs     앱 메뉴: 파일 편집 보기 ... (앱이 내보낼 때만)
│       ├── wifi.rs  battery.rs  clock.rs
├── dock/src/               하단 독 (layer-shell 클라이언트, iced)
│   ├── main.rs
│   └── apps.rs             ← 독에 고정할 앱 목록 (바 모양은 seon-theme 의 dock 값)
└── compositor/src/
    ├── main.rs             진입점, 이벤트 루프
    ├── state.rs            전역 상태 Seon, 프로그램 실행(spawn)
    ├── keybinds.rs         단축키 테이블        ← 단축키 추가는 여기
    ├── input.rs            키보드/마우스 → 단축키 or 앱으로 전달
    ├── backend/
    │   └── winit.rs        기존 데스크탑 위 창으로 실행 (개발용)
    ├── ipc.rs              패널에 포커스 변경 알림 (유닉스 소켓)
    ├── settings.rs         설정 파일 변경 감지 → 반영
    ├── decorations/        서버측 타이틀바: mod.rs (버튼 배치·클릭), draw.rs (SVG → 텍스처)
    ├── render/             화면 그리기 (백엔드와 무관)
    │   ├── mod.rs          레이어·창 순서대로 그리기, 메뉴 나타나는 애니메이션
    │   ├── blur.rs/.frag   반투명 블러 (가우시안 + 둥근 모서리)
    │   ├── wallpaper.rs/.frag  바탕화면 그라데이션 (팔레트 색)
    │   ├── shadow.rs/.frag 창·독·메뉴 그림자 + 창 테두리
    │   └── rounded.rs/.frag    창 본문 둥근 모서리
    ├── handlers/           Wayland 프로토콜 (프로토콜 하나 = 파일 하나)
    │   ├── mod.rs          seat, 클립보드, output
    │   ├── compositor.rs   표면 커밋
    │   ├── xdg_shell.rs    일반 앱 창 (최대화/최소화 요청 포함)
    │   ├── decoration.rs   타이틀바를 컴포지터가 그리도록 협상 (xdg-decoration)
    │   ├── layer_shell.rs  바/독/런처용 표면
    │   ├── appmenu.rs      Qt/KDE 앱 메뉴의 D-Bus 주소 받기
    │   ├── gtk_shell.rs    GTK 앱 메뉴의 D-Bus 주소 받기 (protocols/gtk-shell.xml)
    │   └── scale.rs        HiDPI 배율 알림 (분수 배율 포함)
    └── wm/                 윈도우 관리 정책    ← 창 배치/포커스/타일링은 여기
        ├── mod.rs
        ├── actions.rs      최대화/복원, 최소화/복원
        └── move_grab.rs    창 드래그 이동
```

## 패널 모듈 추가하기

`panel/src/modules/` 에 파일을 하나 만들고 `Module` 구현:

```rust
pub struct Volume { level: u8 }

impl Module for Volume {
    fn tick(&mut self) { /* 1초마다: 상태 읽기 */ }
    // fn update(&mut self, msg: &Message) -> Task<Message>  ← Focus 등 이벤트가 필요하면
    fn view(&self, fx: &Fx) -> Option<Element<'_, Message>> {
        Some(fx.text(0, format!("음량 {}%", self.level)).into())
    }
}
```

그리고 `modules/mod.rs` 의 `left()` 또는 `right()` 목록에 한 줄 추가. 모듈은 `#[derive(Debug)]` 필요.

- **페이드는 자동**: 모듈 상태(Debug 출력)가 바뀌면 그 모듈이 다시 페이드인. `fx.text(i, ..)`, `fx.icon(i, ..)` 의 `i` 순서대로 45ms 간격으로 나타남
- 아이콘은 `icons/src/lib.rs` 에 SVG 를 만드는 함수 하나 추가. 규칙: 둥근 끝/모서리, 선 두께 `STROKE`(2.3)·`GLYPH_STROKE`(1.5), 꺼진 부분은 `DIM`

## 앱 메뉴 (전역 메뉴) 동작 방식

```
앱 ──(Wayland: org_kde_kwin_appmenu)──▶ 컴포지터: "내 메뉴는 D-Bus :1.42 /MenuBar/1 에 있음"
컴포지터 ──(유닉스 소켓, seon-ipc)──▶ 패널: 포커스 = app_id, 제목, 메뉴 주소
패널 ──(D-Bus: com.canonical.dbusmenu GetLayout)──▶ 앱: 파일, 편집, 보기 ...
패널: 누르면 그 아래 메뉴 창(seon-menu) ──(누른 항목)──▶ 앱: Event(id, "clicked") / org.gtk.Actions.Activate
```

- 앱 이름: `<app_id>.desktop` 의 `Name[ko]` / `Name`. 메뉴가 없어도 항상 표시
- 메뉴: 앱이 내보낼 때만 표시
  - Qt/KDE: `org_kde_kwin_appmenu` + `com.canonical.dbusmenu` (KDE 플랫폼 테마가 있어야 내보냄)
  - GTK3/4: `gtk_shell1` + `org.gtk.Menus` (`GtkApplication` 에 메뉴바가 있는 앱)
- **패널이 메뉴를 띄우는 동안 앱은 창 안 메뉴바를 숨긴다**
  - 패널이 IPC 에 접속하며 `shows-menu` 를 보냄 → 컴포지터가 GTK 앱에 `global_menu_bar` 능력을 알림 → GTK 가 메뉴바를 숨김
  - 패널이 꺼지면 능력을 거둬들여서 앱이 즉시 메뉴바를 다시 보여줌
  - GTK3 는 `gsettings-desktop-schemas` 패키지가 있어야 이 값을 읽는다 (일반 데스크탑엔 기본 설치)
  - Qt/KDE 앱은 KDE 플랫폼 테마가 전역 메뉴를 감지하면 스스로 숨김
- 드롭다운: 누르면 하위 항목을 읽어(`menus::open`) 레이어 표면으로 띄우고(`dropdown.rs`), 누르면 실행(`menus::activate`)
  - 블러·그림자·나타나기(페이드 + 살짝 내려옴)는 컴포지터가 `seon-menu` 이름을 보고 그린다
  - Esc, 바깥 클릭(포커스 잃음), 같은 항목 다시 누르기 → 닫힘
  - 하위 메뉴 안의 하위 메뉴는 아직 `›` 표시만 (TODO)
- 시험: `cargo run -p seon-panel --example fake_menu` 가 출력한 줄을 `SEON_TEST_FOCUS` 로 주고 컴포지터 실행

## 독 앱 추가하기

`dock/src/apps.rs` 의 `APPS` 에 한 줄 추가. 아이콘은 테마 이름(예: `firefox`)으로 찾고, 없으면 첫 글자로 표시.

## 디자인 (`design/`, `theme/`)

macOS(반투명 재질, 얇은 테두리, 신호등) + Material 3(톤 색, 알약 버튼, 큰 카드) 중간 스타일.

1. `design/` 의 HTML 예제에서 모양을 정하고 (`node design/render.js` → 이미지)
2. 색은 `theme/src/palette.rs` (어두움 `DARK` / 밝음 `LIGHT`), 크기·모서리는 `theme/src/lib.rs` 에 옮긴다
3. 앱은 `seon-ui` 부품을 쓰면 끝 — `.theme(|_| seon_ui::theme(mode))` 만 주면 부품이 그 모드 색을 쓴다

| 스타일 시트 | 코드 |
|---|---|
| 버튼·세그먼트·스위치·칩·입력·슬라이더·카드·메뉴·글자 | `ui/src/*.rs` (`cargo run -p seon-ui --example gallery [-- light]`) |
| 호버·누름·선택 애니메이션 | `ui/src/surface.rs` + `motion.rs` (seon-anim, 설정의 애니메이션 끄기 반영) |
| 반투명 재질 + 블러 | 앱은 `material` 색, 블러는 컴포지터 `blur.rs` |
| 바탕화면 그라데이션 | 컴포지터 `wallpaper.frag` (팔레트의 `wallpaper`) |
| 창 그림자·테두리·둥근 모서리 | 컴포지터 `shadow.frag`, `rounded.frag` |

주의: iced 의 `svg` 위젯은 반투명 선을 어둡게 그린다 (알파를 두 번 곱함). 아이콘은 `seon_ui::icon` 을 쓴다.
반투명 배경은 창 배경색이 아니라 위젯(container)으로 칠해야 컴포지터와 알파 방식이 맞는다.

글꼴은 **Pretendard** (한글 11,172자 전부, SIL OFL 1.1 — 무료, 앱에 넣어 배포 가능).
`theme/fonts/` 의 파일을 각 앱 바이너리에 넣어서 시스템에 설치 안 돼 있어도 똑같이 보인다.

독 바 모서리는 초타원(지수 `dock::CORNER`): 원을 잘라 붙인 모서리보다 곡선이 부드럽게 이어진다.
컴포지터 블러(`blur.frag`)도 같은 지수로 잘라서 모양이 맞는다.

## 설정 (`config/`, `settings/`)

`~/.config/seonos/settings.conf` 한 파일. 설정 앱이 저장하면 컴포지터·패널·독이 1초 안에 반영.

| 키 | 기본값 | 효과 |
|---|---|---|
| `mode` | dark | 색 모드. `dark` / `light` (설정 앱, 패널, 독, 타이틀바, 바탕화면, GTK 앱) |
| `blur` | true | 패널·독·메뉴 뒤 블러 (컴포지터) + 배경 투명도 (패널·독) |
| `animations` | true | 패널 페이드, 부품 호버·선택, 메뉴 나타나기 |
| `scale` | 1.0 | 화면 배율 (HiDPI) |
| `buttons` | left | 창 버튼 위치. `left` = macOS (닫기·최소화·최대화), `right` = Windows (최소화·최대화·닫기) |

새 설정 추가: `config/src/lib.rs` 에 필드 → `settings/src/sections/` 에 컨트롤 → 쓰는 곳에서 `settings.xxx` 읽기.

## 블러 동작 방식 (`compositor/src/render/blur.rs`)

1. 블러 대상 레이어(패널·독·런처) **아래 장면**(창 + 배경)을 1/4 크기 텍스처에 그림
2. 그 텍스처를 가우시안 셰이더로 흐리게 + 둥근 모서리로 잘라서 레이어 바로 뒤에 그림

대상과 모서리 반경은 `blur.rs` 의 `TARGETS` (레이어 namespace 기준).

## 창 타이틀바 (`compositor/src/decorations/`)

- `xdg-decoration` 을 지원하는 앱(foot, iced/winit 앱 등)은 컴포지터가 타이틀바를 그린다
- 버튼 배치는 `layout()` 표 하나를 그리기와 클릭 판정이 같이 씀 → 버튼 추가/이동은 거기만 고치면 됨
- 스스로 타이틀바를 그리는 GTK 앱(CSD)은 설정이 바뀔 때 `gsettings ... button-layout` 을 같이 바꿔서 배치를 맞춤
- 타이틀바 모양은 SVG 로 만들고 resvg 로 화면 배율에 맞는 픽셀로 그림 (상태가 같으면 캐시)
- 최소화한 창은 `Super+Shift+M` 으로 복원 (독에서 복원은 TODO)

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
| Super + M       | 최소화            |
| Super + Shift+M | 최소화한 창 복원  |
| Super + ↑       | 최대화/복원       |
| Super + Esc     | 컴포지터 종료     |

> 호스트 데스크탑(GNOME 등)이 Super 키를 먼저 가로챌 수 있다. 그럴 땐 `keybinds.rs` 에서 `mods.logo` 를 `mods.alt` 로 바꿔서 테스트.

## 앞으로 할 것

| 기능 | 위치 | 방법 |
|------|------|------|
| 윈도우 관리 (타일링, 스냅, 워크스페이스) | `wm/` | `place_new_window`, `focus_window` 수정. 워크스페이스는 `Space` 를 여러 개 두거나 창을 unmap/map |
| 창 크기 조절 | `handlers/xdg_shell.rs` | `resize_request` 구현 (Smithay `smallvil` 예제의 `resize_grab.rs` 참고) |
| 독: 실행 중 표시 | `dock/` | `wlr-foreign-toplevel-management` 프로토콜로 열린 창 목록 받기 |
| 다중 모니터 | `compositor/` | 지금은 출력 1개 기준 (`space.outputs().next()`) |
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
