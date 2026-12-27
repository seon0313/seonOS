# 로그인 (`login/`, `greeter/`)

컴퓨터를 켠 뒤와 로그아웃한 뒤에 똑같은 로그인 화면이 뜬다. 비밀번호가 맞으면 로그인 요소가 사라져 배경만 남고, 거기에 상단바·독·창이 나타난다. 로그아웃은 거꾸로. 그 사이에 검은 화면은 없다.

## 짜임새

```
seon-login (루트 서비스)
├── seon-login --worker ── seon-compositor --greeter ── seon-greeter      계정 seon-greeter, 화면 하나(tty)
└── seon-login --worker ── seon-compositor --session ── 상단바, 독, 앱     로그인한 사람, 다른 화면(tty)
```

1. 비밀번호가 맞으면 그 사람의 세션을 **보이지 않는 다른 화면에** 연다. 로그인 화면은 "확인하고 있어요" 그대로
2. 세션이 배경, 상단바, 독까지 다 그리면 로그인 요소가 사라진다 (0.24초)
3. 배경만 남았을 때 화면을 넘긴다. 앞 컴포지터의 그림은 다음 것이 첫 그림을 낼 때까지 남아 있고, 둘 다 같은 배경이라 넘어간 것이 보이지 않는다
4. 상단바와 독이 나타나고, 로그인 화면은 끝난다

로그아웃할지 묻는 창이 뜨면 로그인 화면을 뒤에서 미리 준비해 두므로(`may-log-out`) 바로 넘어간다. 취소하면 준비하던 것을 끝낸다.

greetd 같은 흔한 방식은 로그인 화면이 **끝난 뒤에** 세션을 시작해서 그 사이가 검다. 값으로 치르는 것: 넘어가는 몇 초 동안 컴포지터가 둘 돌고(메모리), 루트로 도는 프로그램을 우리가 맡는다. 그래서 루트로 하는 일은 확인, 세션 열기, 화면 넘기기뿐이고 그리기는 모두 권한 없는 계정이 한다.

| 파일 | 하는 일 |
|---|---|
| `src/daemon.rs` | 차례: 누구를 띄우고 언제 넘길지 |
| `src/worker.rs` | 세션 하나: PAM, 권한 내려놓기, 컴포지터 실행 |
| `src/pam.rs` | libpam 부르기 (실행할 때 찾으므로 개발용 패키지가 필요 없다) |
| `src/wire.rs` | 서비스 ↔ 컴포지터의 말 |
| `src/secret.rs` | 비밀번호. 출력하면 가려지고, 버릴 때 지운다 |
| `../greeter/` | 로그인 화면 (iced) |
| `../compositor/src/login.rs` | 컴포지터 쪽 차례. 창 모드도 여기 |
| `../compositor/src/render/scene.rs` | 상단바·독·창이 나타나고 사라지는 움직임 |
| `../compositor/src/backend/{drm,seat}.rs` | 모니터에 바로 그리기, 장치 권한 (logind) |

- 비밀번호는 물려받은 소켓으로만 오가고, 명령줄·환경 변수·파일·기록에 남지 않는다
- 로그인 화면은 마지막에 로그인한 사람의 배경, 색 모드, 배율로 뜬다 (`/var/lib/seon-login/look`). 다른 사람이 들어가면 확인하는 동안 그 사람의 배경으로 바뀐다
- 여러 사람이 쓰는 컴퓨터에서는 이름을 누르거나 위아래 화살표로 고른다
- 로그인 화면이 1분 안에 네 번 죽으면 그만두고 글자 로그인(tty1)으로 넘긴다

## 창으로 보기 (설치 없이)

```bash
cargo build && cargo run -p seon-compositor -- --login
```

지금 쓰는 데스크탑 안의 창에서 로그인 화면부터 시작한다. 비밀번호는 내 계정의 것. 그냥 실행하면 바탕화면부터 시작하고, 로그아웃하면 로그인 화면이 나온다. 창을 끝내려면 `Super+Shift+Esc` 나 창 닫기.

## 실제 화면에서 쓰기

설치를 대신 해 주는 스크립트는 일부러 두지 않았다. 지금 쓰는 로그인 방식은 3번을 하기 전까지 그대로다. **가상 머신에서 먼저** 해 보기를.

### 1. 빌드하고 놓기

```bash
# Fedora
sudo dnf install libinput-devel mesa-libgbm-devel systemd-devel
# Debian, Ubuntu
sudo apt install libinput-dev libgbm-dev libudev-dev

cargo build --release --workspace --features seon-compositor/tty
sudo install -m 755 target/release/seon-{login,greeter,compositor,panel,dock,settings,ime} /usr/local/bin/

# 로그인 화면을 돌릴 계정 (비밀번호 없음, 로그인할 수 없음)
sudo useradd --system --no-create-home --home-dir /var/lib/seon-login/home --shell /usr/sbin/nologin seon-greeter

sudo install -m 644 login/files/seon-login.service /etc/systemd/system/
sudo install -m 644 login/files/pam.d/seon-login-greeter /etc/pam.d/
sudo install -m 644 login/files/pam.d/seon-login.fedora /etc/pam.d/seon-login    # Debian, Ubuntu 는 seon-login.debian
sudo systemctl daemon-reload
```

### 2. 한 번 띄워 보기

하던 일을 저장하고 데스크탑에서 로그아웃한 뒤, `Ctrl+Alt+F3` 의 글자 화면에 로그인해서:

```bash
sudo systemctl start seon-login
```

끝내기: `Ctrl+Alt+F3` 으로 돌아와 `sudo systemctl stop seon-login`. 다시 켜면 원래 로그인 화면이 뜬다. 기록은 `journalctl -b -u seon-login`.

### 3. 켤 때마다 쓰기

```bash
sudo systemctl disable gdm          # 지금 쓰는 것 (sddm, lightdm ...)
sudo systemctl enable seon-login
```

### 되돌리기

```bash
sudo systemctl disable seon-login
sudo systemctl enable gdm
```

화면이 안 나오면 `Ctrl+Alt+F3` 의 글자 화면에서 위를 하고 다시 켠다. 그것도 안 되면 부팅 메뉴에서 커널 줄 끝에 `systemd.unit=multi-user.target` 을 붙여 글자로 켠다.

## 해 본 것과 못 해 본 것

- 해 본 것: Ubuntu 24.04 가상 머신(QEMU, 소프트웨어 그리기)에서 켜기, 틀린 비밀번호, 로그인, 로그아웃, 다시 로그인, `Ctrl+Alt+F` 로 오가기, 세션이나 로그인 화면이 갑자기 죽을 때, 서비스 멈추기
- 못 해 본 것: Fedora(SELinux 포함), 실제 그래픽 카드와 모니터, 노트북, 지문
- 아직 없는 것: 모니터 여러 개, 화면 잠금, 만료된 비밀번호를 여기서 바꾸기
