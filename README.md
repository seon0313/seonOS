# seonOS

[Smithay](https://github.com/Smithay/smithay) 기반의 Rust Wayland 데스크탑 환경.

## 구조

컴포지터는 "창 그리기 + 입력 전달 + 정책"만 담당하고,
바 · 독(런처 포함) 같은 셸 UI는 **별도 프로그램**(layer-shell 클라이언트)으로 만든다.
(GNOME Shell처럼 전부 컴포지터에 넣는 방식보다 단순하고 하나가 죽어도 전체가 죽지 않는다.)

```
seonOS/
├── Cargo.toml              워크스페이스
├── anim/                   공용 애니메이션 (컴포지터·바·독·런처 모두 사용)
├── config/                 시스템 설정 파일 읽기/쓰기/감시 (색 모드, 배경, 블러, 애니메이션, 배율, 창 버튼 위치, 입력기)
├── apps/                   앱 목록과 아이콘 (독, 런처, 확인 창이 함께 쓴다)
│   └── src/
│       ├── pinned.rs       ← 독에 고정할 앱 목록과 아이콘
│       ├── own.rs          ← 흔한 앱에 쓰는 seonOS 그림
│       ├── installed.rs    설치된 앱 읽기 (.desktop), 자주 쓰는 순서
│       ├── running.rs      열려 있는 창 → 앱
│       └── icons.rs, tile.rs  아이콘을 독과 같은 판 모양으로
├── wallpapers/             바탕화면 그림 (밝은·어두운 짝 + 미리보기) ← 배경 추가는 여기
├── theme/                  공용 디자인 값 (어두움/밝음 팔레트, 모서리, 크기, 초타원 모양) — design/tokens.css 를 코드로
├── ui/                     공용 UI 부품 (iced) — design/components.css 를 위젯으로, 애니메이션 포함
│   └── examples/           gallery.rs 부품 모음 (스타일 시트와 비교용), cursors.rs 포인터 모양 모음
├── design/                 디자인 예제 (HTML → 이미지). 여기서 정하고 theme/ 에 옮긴다
├── icons/                  공용 아이콘 (Wi-Fi, 배터리 0~100, 창 버튼 글리프) — 모두 같은 디자인 규칙
│   ├── cursors/            마우스 포인터 그림 25개 (SVG, 32 격자)
│   └── src/cursor.rs       포인터 크기, 클릭 지점, 이름표
├── ipc/                    컴포지터 ↔ 셸 UI 통신 (포커스된 앱, 열린 창, 재질 판 모양, 레이어 숨기기, 런처 열고 닫기, 복사, 로그아웃 묻기, 끝나는 화면, 로그인)
├── hangul/                 두벌식 조합, 초성, 영문 자판으로 친 한글 (입력기와 런처 찾기가 함께 쓴다)
├── ime/src/                한글 입력기 seon-ime (input-method 클라이언트, 화면 없음)
│   ├── typing.rs           키 하나마다 무엇을 할지
│   └── main.rs             Wayland 연결
├── login/                  로그인 서비스 seon-login: 비밀번호 확인(PAM), 세션 열기, 화면 넘기기 → login/README.md
│   └── files/              systemd 서비스와 PAM 설정 (손으로 놓는다)
├── greeter/src/            로그인 화면 (layer-shell 클라이언트, iced)
│   ├── main.rs             동작
│   ├── view.rs             배치와 그리기
│   ├── part.rs             요소마다 나타나고 사라지는 움직임
│   └── glass.rs            비밀번호 칸의 바탕
├── setup/src/              설치 앱 seon-setup (layer-shell 클라이언트, iced). 화면만 있고 디스크를 만지지 않는다
│   ├── app.rs              상태와 동작
│   ├── intro.rs, ink.rs    손글씨 Welcome 의 시간표와 획
│   ├── stage.rs            손글씨 → 창으로 펼쳐지기, 독으로 들어가고 나오기, 창 버튼
│   ├── turn.rs, wrap.rs    화면 넘기기, 나타나기
│   ├── parts.rs, look.rs   설치 앱만 쓰는 부품과 색
│   ├── pages/              ← 화면 하나 = 파일 하나 (인터넷, 테마, 화면 및 창, 계정, 디스크, 확인, 설치)
│   └── engine/             설치 실행부: fake.rs (기본값, 지어낸 것), external.rs (다른 프로그램에 맡기기)
├── settings/src/           설정 앱 (iced + seon-ui): 왼쪽 섹션 목록 + 오른쪽 카드들
│   ├── ui.rs               설정 앱만 쓰는 부품 (사이드바, 목록 항목)
│   ├── thumb.rs            배경화면 미리보기
│   └── sections/           ← 설정 섹션 하나 = 파일 하나 (테마, 창, 디스플레이, 이 컴퓨터 정보)
├── panel/src/              상단 패널 (layer-shell 클라이언트, iced)
│   ├── main.rs             왼쪽 모듈 | 빈 공간 | 상태 알약 | 시계, IPC 수신, 페이드 관리
│   ├── ui.rs               모듈 공용 그리기 도구 (글꼴, 색, 페이드, 알약)
│   ├── popup.rs            떠 있는 것(메뉴, 제어센터, 확인 창)의 열고 닫기
│   ├── plate.rs            제어센터와 확인 창의 바탕 판
│   ├── dropdown.rs         메뉴 펼침 (레이어 표면 "seon-menu")
│   ├── logo_menu.rs        ← 로고를 누르면 열리는 시스템 메뉴의 항목
│   ├── ask.rs              확인 창 (레이어 표면 "seon-ask"): 재시동, 종료, 로그아웃
│   ├── control/            제어센터 (레이어 표면 "seon-control"): mod.rs (동작), view.rs (그리기), kept.rs (사라지는 중인 것)
│   ├── system/             실제 기기 상태와 명령: wifi, bluetooth, battery, power, levels (밝기·소리), session (잠자기·재시동·종료)
│   ├── menus/              앱이 내보낸 메뉴 읽기·실행: dbusmenu.rs (Qt/KDE), gtk.rs (GTK)
│   ├── examples/fake_menu.rs  메뉴 시험용 가짜 앱
│   └── modules/            ← 패널 요소 하나 = 파일 하나
│       ├── mod.rs          Module trait + 왼쪽/오른쪽 목록
│       ├── logo.rs         OS 로고 (assets/logo.svg), 누르면 시스템 메뉴
│       ├── app_name.rs     포커스된 앱 이름 (항상 표시)
│       ├── app_menu.rs     앱 메뉴: 파일 편집 보기 ... (앱이 내보낼 때만)
│       ├── wifi.rs  bluetooth.rs  battery.rs  clock.rs
├── dock/src/               하단 독 (layer-shell 클라이언트, iced)
│   ├── main.rs
│   ├── geometry.rs         커서를 따라 커지는 계산
│   ├── art.rs              아이콘 SVG → 픽셀
│   ├── bar.rs              독 위젯 (런처가 열리면 같은 판이 위로 자란다)
│   ├── badge.rs            설치 앱 아이콘의 말풍선과 진행 막대
│   └── launcher/           런처
│       ├── mod.rs          동작: 치기, 고르기, 열기
│       ├── motion.rs       열리고 닫히는 정도에 따른 높이·폭·모서리
│       ├── view.rs         그리기
│       ├── search.rs       찾기 (이름, 초성, 영문 자판으로 친 한글)
│       └── calc.rs         계산
└── compositor/src/
    ├── main.rs             진입점, 이벤트 루프
    ├── state.rs            전역 상태 Seon, 프로그램 실행(spawn)
    ├── keybinds.rs         단축키 테이블        ← 단축키 추가는 여기
    ├── input.rs            키보드/마우스 → 단축키 or 앱으로 전달
    ├── backend/
    │   ├── winit.rs        기존 데스크탑 위 창으로 실행 (개발용)
    │   ├── drm.rs          모니터에 바로 (DRM/KMS + libinput, `--features tty`)
    │   └── seat.rs         그 장치들을 쓸 권한과 화면 넘겨받기 (logind)
    ├── login.rs            로그인 화면 ↔ 바탕화면의 차례
    ├── setup.rs            설치 앱을 띄우는 차례 (`--setup`): 독과 상단바 숨기기, 둘러보기, 끝나는 화면
    ├── ipc.rs              셸 UI 와 통신 (유닉스 소켓)
    ├── settings.rs         설정 파일 변경 감지 → 반영
    ├── decorations/        서버측 타이틀바: mod.rs (버튼 배치·클릭), draw.rs (SVG → 텍스처)
    ├── cursor/             마우스 포인터: mod.rs (앱의 요청), art.rs (SVG → 픽셀), theme.rs (테마 파일로 내보내기)
    ├── render/             화면 그리기 (백엔드와 무관)
    │   ├── mod.rs          레이어·창 순서대로 그리기
    │   ├── plate.rs/.frag  셸 UI 의 반투명 판 (모양, 채도), 메뉴·제어센터·확인 창이 나타나고 사라지는 애니메이션
    │   ├── blur.rs/.frag   판 뒤 블러 (가우시안)
    │   ├── wallpaper.rs    바탕화면 그림 (화면에 맞춰 줄이기, 겹쳐 바꾸기)
    │   ├── pointer.rs      마우스 포인터
    │   ├── appear.rs       새 창이 떠오르는 움직임
    │   ├── curtain.rs      확인 창 뒤의 어두운 막, 끝나는 화면 (잠자기·종료)
    │   ├── scene.rs        로그인·로그아웃할 때 상단바, 독, 창이 나타나고 사라지는 움직임
    │   ├── tone.rs         색 모드·블러가 바뀌는 동안의 사이 모습
    │   ├── shadow.rs/.frag 창·독·메뉴 그림자 + 창 테두리
    │   └── rounded.rs/.frag    창 본문 둥근 모서리
    ├── handlers/           Wayland 프로토콜 (프로토콜 하나 = 파일 하나)
    │   ├── mod.rs          seat, 클립보드, output
    │   ├── compositor.rs   표면 커밋
    │   ├── xdg_shell.rs    일반 앱 창 (최대화/최소화 요청 포함)
    │   ├── decoration.rs   타이틀바를 컴포지터가 그리도록 협상 (xdg-decoration)
    │   ├── layer_shell.rs  바/독용 표면
    │   ├── text_input.rs   입력 칸 ↔ 입력기 (한글)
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
    fn system(&mut self, s: &System) { /* 기기 상태가 바뀔 때: 필요한 값 꺼내기 */ }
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

## 로고 메뉴와 확인 창 (`panel/src/logo_menu.rs`, `panel/src/ask.rs`)

상단바의 로고를 누르면 열린다. 마우스나 위아래 화살표로 고르고 Enter 나 클릭으로 누른다. Esc, 바깥 클릭, 로고를 다시 누르면 닫힌다.

| 항목 | 하는 일 |
|---|---|
| 이 컴퓨터에 관하여, 시스템 설정 | 설정 앱을 그 화면으로 연다 |
| 잠자기 | 바로 잠자기 (logind `Suspend`). 깨어나면 화면이 돌아온다 |
| 재시동, 시스템 종료 | 확인 창을 거쳐 logind `Reboot` / `PowerOff` |
| 로그아웃 (`Super+Esc`) | 확인 창을 거쳐 앱을 모두 닫고 로그인 화면으로 |

- 확인 창은 닫힐 앱의 아이콘과 수를 보여준다. 답할 때까지 다른 창, 상단바, 단축키는 반응하지 않는다. Enter = 하기, Esc = 취소, Tab = 단추 옮기기
- **재시동·종료·잠자기는 컴퓨터 전체에 듣는다.** 다른 데스크탑 안의 창으로 띄웠을 때도 그 컴퓨터(가상 머신이면 가상 머신)가 꺼진다
- logind 가 받아들인 뒤에 화면이 어두워지고, 다 어두워지면 놓아준다 (delay inhibitor). 권한이 없거나 다른 앱이 막으면 화면은 그대로 두고 까닭을 알려준다
- 저장하지 않은 앱에 먼저 물어보지는 않는다 (TODO)
- `Super+Shift+Esc` 는 묻지 않고 컴포지터를 바로 끝낸다 (실제 세션이면 로그인 화면으로). 컴포지터가 혼자 하므로 상단바가 멈췄을 때도 빠져나올 수 있다
- 메뉴 항목 추가 = `logo_menu.rs` 의 `items` 에 한 줄

## 독 앱 추가하기

`apps/src/pinned.rs` 의 `APPS` 에 하나 추가: 이름, 아이콘(64×64 SVG 조각), 실행할 명령 후보, 창의 app_id(실행 점).

- 커서를 올리면 가까운 아이콘일수록 커진다. 곡선과 거리는 `theme` 의 `dock::MAGNIFY`, `REACH`
- 아이콘은 매 크기·위치마다 SVG 에서 새로 그려서 커지는 동안에도 또렷하다 (`art.rs`)
- 실행 점: 컴포지터가 열린 창의 app_id 목록을 IPC 로 알려준다

## 런처 (`dock/src/launcher/`)

독의 맨 왼쪽 아이콘이나 `Super+Space` 로 열린다. 독의 판이 그대로 위로 자라며 앱이 나타나고, 치면 찾은 만큼만 남아 판이 줄어든다.
Esc, 바깥 클릭, 다른 창으로 옮겨 감, 앱을 열면 닫힌다. 열고 닫는 것은 컴포지터가 정하고(`wm::set_launcher`) 독은 따라 움직인다.

| 찾는 것 | 예 |
|---|---|
| 앱 (이름, 영어 이름, 키워드) | `터미널`, `term` |
| 초성 | `ㅅㅈ` → 사진 |
| 한/영을 잊고 친 것 | `tkwls` → 사진, `ㅅㄷ그` → term |
| 설정 화면 | `배경`, `배율` → 설정의 그 화면이 바로 열린다 |
| 계산 | `12*128`, `(3+4)/2`. Enter 로 복사 |

- 앱은 `$XDG_DATA_DIRS` 의 `applications/*.desktop` 에서 읽는다 (Flatpak 포함). 설치하거나 지우면 바로 바뀐다 (inotify)
- 다른 데스크탑 전용(`OnlyShowIn`)이나 숨긴(`NoDisplay`) 앱은 나오지 않는다. 그래서 GNOME 설정은 없고 seonOS 설정이 나온다
- 찾은 것이 여럿이면 이름이 맞는 앱이 먼저, 그다음 자주 연 앱. 연 횟수는 `~/.local/state/seonos/launcher` 에만 남는다
- 아이콘은 모두 독과 같은 판 모양이다 (`apps/src/icons.rs`)
  1. 터미널, 파일, 브라우저처럼 흔한 앱: seonOS 그림. 같은 종류가 여럿이면 하나만 쓰고 나머지는 2번
  2. 그 밖의 앱: 앱의 아이콘을 줄여 옅은 판 위에
  3. 아이콘이 없는 앱: 이름의 첫 글자
- seonOS 그림을 다른 앱에도 쓰려면 `apps/src/own.rs` 의 표에 `.desktop` 이름을 한 줄 추가

## 설치 앱 (`setup/`)

설치 USB 로 켰을 때 뜰 화면. 배경만 보이다가 손글씨 Welcome 이 써지고, 그것이 펼쳐져 창이 된다. 개발 중에는 창으로 띄운다.

```sh
cargo build && cargo run -p seon-compositor -- --setup
```

> **지금은 가짜 설치다.** 화면에 나오는 디스크와 Wi-Fi 는 지어낸 것이고, 설치는 9초 동안 숫자만 센다.
> 디스크, 네트워크, 계정, 전원은 바뀌지 않는다. 설치 USB 를 만드는 기능도 여기에는 없다.

- **Try seonOS**: 창이 독으로 들어가고 독과 상단바가 나타난다. 독의 손글씨 아이콘으로 다시 연다. 다른 창이나 런처를 열면 스스로 독으로 들어간다
- **seonOS 설치**: 인터넷 → 테마 → 화면 및 창 → 계정 → 디스크 → 확인. 테마와 창 버튼은 고르는 대로 화면에 바로 보인다. 설치하는 동안에도 데스크탑을 쓸 수 있고 독 아이콘이 진행 상황을 알린다
- 고른 설정은 임시 파일(`$XDG_RUNTIME_DIR/seonos-setup-<번호>/`)에만 적는다. 쓰던 `~/.config/seonos/settings.conf` 는 그대로다
- 재시동은 끝나는 화면을 보여준 뒤 로그인 화면으로, 시스템 종료는 이 창만 닫는다. 로고 메뉴의 재시동·종료·잠자기도 `--setup` 창에서는 화면만 흉내 낸다. 계정을 만들지 않으므로 로그인 화면에는 지금 컴퓨터의 계정이 나온다
- `SEONOS_SETUP_FAIL=1` 을 앞에 붙이면 첫 번째 설치가 57%에서 실패한다 (실패 화면 확인용)
- 진짜 설치를 붙이는 자리: `seon-compositor --session --setup` 으로 켜고 `SEONOS_INSTALLER` 에 명령을 적으면 그 프로그램에 줄로 시키고 줄로 듣는다. 주고받는 말은 `setup/src/engine/external.rs` 머리말. 창 모드에서는 이 값을 무시한다

## 한글 입력 (`ime/`, `hangul/`)

컴포지터가 켜질 때 `seon-ime` 가 함께 켜진다. 따로 설치하거나 켤 것은 없고, seonOS 안의 앱과 런처에서 두벌식으로 조합된다.

- 한글 ↔ 영문: `한/영`, 오른쪽 `Alt`, `Shift+Space`
- 비밀번호 칸은 늘 영문이다. 친 글자는 어디에도 남기지 않는다
- 입력 칸을 Wayland(`text-input-v3`)로 알리는 앱에서 된다: GTK3·GTK4, foot, iced 앱 등
- 한자 변환은 없다. 다른 입력기를 쓰려면 설정 파일에 그 명령을 적고 seonOS 를 다시 켠다: `input_method = fcitx5 --disable ibusfrontend`
- 바깥 데스크탑의 입력기 설정(`GTK_IM_MODULE` 등)은 안쪽 앱에 물려주지 않는다. 바깥 입력기와 이어지면 조합이 어긋난다

## 제어센터 (`panel/src/control/`, `panel/src/system/`)

상단바의 Wi-Fi·Bluetooth·배터리 알약을 누르면 열린다. 바깥을 누르거나 Esc 로 닫힌다.

| 항목 | 연결 |
|---|---|
| Wi-Fi 켜고 끄기, 목록, 연결 | NetworkManager (D-Bus) |
| Bluetooth 켜고 끄기, 페어링된 기기 연결 | BlueZ (D-Bus) |
| 배터리, 남은 시간 | UPower. 없으면 `/sys/class/power_supply` |
| 전원 모드 | power-profiles-daemon / tuned-ppd |
| 밝기 | `/sys/class/backlight` 읽기, logind 로 바꾸기 |
| 소리 | PipeWire (`wpctl`) |

- 기기나 서비스가 없으면 그 항목은 숨기거나 "장치 없음"으로 흐리게 (가상 머신)
- Wi-Fi 비밀번호는 D-Bus 로만 전달한다. 로그·명령줄·파일에 남기지 않고, 저장은 NetworkManager 가 한다
- 새 기기 추가 = `system/` 에 파일 하나: `Service` 를 구현하면 신호 듣기·다시 읽기·재접속은 `serve` 가 한다

바뀌는 것은 모두 움직인다. 도중에 되돌려도 그 자리에서 이어지고, 설정에서 애니메이션을 끄면 바로 바뀐다.

| 바뀌는 것 | 움직임 | 부품 (`ui/src/`) |
|---|---|---|
| 첫 화면 ↔ 목록 화면 | 옆으로 밀리며 겹쳐 넘어가고, 판 높이가 함께 바뀐다 | `pages.rs` |
| 네트워크·기기가 나타나고 사라짐, 순서가 바뀜 | 자리를 벌리거나 좁히며, 새 자리로 미끄러지며 | `rows.rs` |
| 비밀번호 칸, 체크 표시, 없는 장치의 카드 | 접었다 펴기 | `reveal.rs` |
| 상태 글자, 이름 굵기, 배터리 색 | 옛것이 사라지고 새것이 떠오르기 | `swap.rs` |
| 신호 막대, 배터리 채움, 소리 물결 | 사이 모습을 지나가기 | `icon.rs` 의 `gauge` |
| 밝기·소리 (밖에서 바뀜, 음소거, 다른 곳을 누름) | 손잡이와 숫자가 미끄러지기. 끄는 동안은 손을 바로 따라간다 | `slider.rs` |
| 전원 모드 | 알약이 고른 칸으로 미끄러지기 | `segmented.rs` |
| 색 모드 | 배경 그림과 같은 420ms 로 모든 색이 넘어가기 | `motion.rs`, 컴포지터 `tone.rs` |

사라지는 것도 사라지는 동안은 그려야 하므로 `kept.rs` 가 잠시 들고 있는다. 판은 내용의 높이를 그대로 따르고, 그릴 때마다 모양을 컴포지터에 알려서 블러와 그림자가 어긋나지 않는다.

## 디자인 (`design/`, `theme/`)

macOS(반투명 재질, 얇은 테두리, 신호등) + Material 3(톤 색, 알약 버튼, 큰 카드) 중간 스타일.

1. `design/` 의 HTML 예제에서 모양을 정하고 (`node design/render.js` → 이미지)
2. 색은 `theme/src/palette.rs` (어두움 `DARK` / 밝음 `LIGHT`), 크기·모서리는 `theme/src/lib.rs` 에 옮긴다
3. 앱은 `seon-ui` 부품을 쓰면 끝 — `.theme(|_| seon_ui::theme(mode))` 만 주면 부품이 그 모드 색을 쓴다

| 스타일 시트 | 코드 |
|---|---|
| 버튼·세그먼트·스위치·칩·입력·슬라이더·카드·메뉴·글자 | `ui/src/*.rs` (`cargo run -p seon-ui --example gallery [-- light]`) |
| 호버·누름·선택 애니메이션 | `ui/src/surface.rs` + `motion.rs` (seon-anim, 설정의 애니메이션 끄기 반영) |
| 화면 넘기기, 목록, 접었다 펴기, 갈아 끼우기 | `ui/src/{pages,rows,reveal,cap,swap}.rs` |
| 반투명 재질 + 블러 | 앱은 `material` 색, 블러는 컴포지터 `blur.rs` |
| 바탕화면 그림 | `wallpapers/images/`, 그리기는 컴포지터 `wallpaper.rs` |
| 독, 런처, 제어센터, 확인 창 치수 | `theme/src/lib.rs` 의 `dock`, `launcher`, `control`, `dialog` |
| 창 그림자·테두리·둥근 모서리 | 컴포지터 `shadow.frag`, `rounded.frag` |

주의: iced 의 `svg` 위젯은 반투명 선을 어둡게 그린다 (알파를 두 번 곱함). 아이콘은 `seon_ui::icon` 을 쓴다.
반투명 배경은 창 배경색이 아니라 위젯(container)으로 칠해야 컴포지터와 알파 방식이 맞는다.

글꼴은 **원티드 산스** (한글 11,172자 전부, SIL OFL 1.1 — 무료, 앱에 넣어 배포 가능). 굵기는 450 / 550 / 650 / 750.
`theme/fonts/` 의 파일을 각 앱 바이너리에 넣어서 시스템에 설치 안 돼 있어도 똑같이 보인다.

## 설정 (`config/`, `settings/`)

`~/.config/seonos/settings.conf` 한 파일. 설정 앱이나 제어센터가 저장하면 컴포지터·패널·독이 바로 반영 (inotify).

| 키 | 기본값 | 효과 |
|---|---|---|
| `mode` | dark | 색 모드. `dark` / `light` (설정 앱, 패널, 독, 타이틀바, 바탕화면, GTK 앱) |
| `wallpaper` | flute | 바탕화면. `flute` 골유리 / `leaves` 잎 / `sea` 수평선. 밝은·어두운 짝은 `mode` 를 따라간다 |
| `blur` | true | 패널·독·메뉴 뒤 블러 (컴포지터) + 배경 투명도 (패널·독) |
| `animations` | true | 패널 페이드, 부품 호버·선택, 메뉴·제어센터, 독 확대, 런처, 새 창, 배경 바꾸기. 끄면 모두 즉시 |
| `scale` | 1.0 | 화면 배율 (HiDPI) |
| `input_method` | seon-ime | 글자 입력기를 켜는 명령. 비우면 안 켠다. 다시 켤 때부터 |
| `buttons` | left | 창 버튼 위치. `left` = macOS (닫기·최소화·최대화), `right` = Windows (최소화·최대화·닫기) |

새 설정 추가: `config/src/lib.rs` 에 필드 → `settings/src/sections/` 에 컨트롤 → 쓰는 곳에서 `settings.xxx` 읽기.

## 블러 동작 방식 (`compositor/src/render/blur.rs`)

1. 셸 UI **아래 장면**(창 + 배경)을 1/4 크기 텍스처에 그림
2. 가로·세로 가우시안으로 흐리게 (CSS `blur(28px)`)
3. 판마다 그 텍스처를 잘라 채도를 올리고(`saturate(1.7)`) 둥근 모서리로 잘라 레이어 바로 뒤에 그림

판의 모양은 셸 UI 가 그리기 직전에 IPC `shape` 로 알려준다 → 독처럼 크기가 계속 바뀌어도 블러·그림자·클릭 영역이 같은 프레임에 바뀐다.
모양을 알리지 않는 레이어(패널, 메뉴)는 표면 전체가 판이다 (`plate.rs`).

## 언제 그리나

바뀐 게 있을 때만 그린다: 창이나 셸 UI 가 새 그림을 냄, 설정이 바뀜, 애니메이션이 진행 중. 가만히 있으면 컴포지터도 셸 UI 도 쉰다.
마우스만 움직였으면(`redraw_pointer`) 판 뒤 블러는 다시 계산하지 않고 지난번 것을 쓴다. 도는 포인터가 떠 있는 동안은 매 프레임 그린다.

## 마우스 포인터 (`icons/src/cursor.rs`, `compositor/src/cursor/`)

바깥 시스템의 포인터를 숨기고 컴포지터가 직접 그린다. 크기는 `SIZE`(28) 하나로 정하고, 클릭 지점도 같은 비율로 줄어 화면 픽셀에 맞춰진다.

- 앱이 이름으로 부탁(`cursor-shape-v1`)하면 그 모양, 직접 그린 그림(`wl_pointer.set_cursor`)을 주면 그 그림, 숨기라면 숨긴다
- 바탕화면과 타이틀바에서는 기본 화살표. 마우스가 가만히 있어도 그 아래 창이 바뀌면 모양이 따라간다
- 포인터 테마 파일만 읽는 앱도 같은 모양을 쓰게, 켤 때 `$XDG_RUNTIME_DIR/seonos/icons` 에 테마를 만들고 컴포지터가 띄우는 앱에 `XCURSOR_*` 로 알려준다
- GTK3 앱은 데스크탑 설정의 테마 이름으로 찾으므로, 같은 폴더에 그 이름으로도 만들어 앞세운다 (설정은 바꾸지 않는다)
- 모양 추가: `icons/cursors/` 에 SVG → `icons/src/cursor.rs` 의 `ALL` 에 한 줄. 확인은 `cargo run -p seon-ui --example cursors` (seonOS 안에서)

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
| `SCENE` | 420ms | Standard | 배경 그림, 색 모드 |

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
sudo apt install libxkbcommon-dev libwayland-dev foot
# 의존성 (Fedora)
sudo dnf install libxkbcommon-devel wayland-devel mesa-libEGL-devel foot

# 기존 데스크탑 안에서 창으로 실행 (패널·독·설정·입력기까지 모두 빌드한 뒤)
cargo build && cargo run -p seon-compositor
# 앱 하나를 같이 띄우려면
cargo run -p seon-compositor -- -c foot
# 로그인 화면부터 (비밀번호는 지금 계정의 것)
cargo run -p seon-compositor -- --login
```

| 단축키          | 동작              |
|-----------------|-------------------|
| Super + Space   | 런처 열기/닫기    |
| Super + Enter   | 터미널 (foot)     |
| Super + Q       | 포커스된 창 닫기  |
| Super + M       | 최소화            |
| Super + Shift+M | 최소화한 창 복원  |
| Super + ↑       | 최대화/복원       |
| Super + Esc     | 로그아웃 (물어본다) → 로그인 화면 |
| Super + Shift + Esc | 묻지 않고 바로 끝내기 |
| Ctrl + Alt + F1~F12 | 다른 화면(tty)으로 (모니터에 바로 띄웠을 때) |

> 호스트 데스크탑(GNOME 등)이 Super 키를 먼저 가로챌 수 있다. 그럴 땐 `keybinds.rs` 에서 `mods.logo` 를 `mods.alt` 로 바꿔서 테스트.
> GNOME 은 `Super+Space` 를 입력 소스 전환에 쓴다. 런처는 독의 맨 왼쪽 아이콘으로도 열린다.

컴퓨터를 켤 때 뜨게 하려면(로그인 화면, 실제 세션) [login/README.md](login/README.md).

## 앞으로 할 것

| 기능 | 위치 | 방법 |
|------|------|------|
| 윈도우 관리 (타일링, 스냅, 워크스페이스) | `wm/` | `place_new_window`, `focus_window` 수정. 워크스페이스는 `Space` 를 여러 개 두거나 창을 unmap/map |
| 창 크기 조절 | `handlers/xdg_shell.rs` | `resize_request` 구현 (Smithay `smallvil` 예제의 `resize_grab.rs` 참고) |
| 독: 실행 중 표시 | `dock/` | `wlr-foreign-toplevel-management` 프로토콜로 열린 창 목록 받기 |
| 다중 모니터 | `compositor/` | 지금은 출력 1개 기준 (`space.outputs().next()`) |
| 화면 잠금 | `login/`, `greeter/` | 로그인 화면을 그대로 쓰되 세션은 끝내지 않기 |
