# 설치 ISO (`iso/`, `install/`)

seonOS 를 USB 에 구워 켜고, 디스크에 설치하는 ISO 를 만든다. 바탕은 Arch Linux(x86_64)와 Arch Linux ARM(aarch64)이고, 두 아키텍처가 같은 스크립트, 같은 메뉴, 같은 설치 프로그램을 쓴다.

```bash
iso/build                 # 둘 다
iso/build x86_64          # 하나만
ZSTD_LEVEL=3 iso/build x86_64   # 시험용: 압축을 약하게 해서 빨리
```

docker 나 podman 만 있으면 된다. 만드는 컴퓨터의 배포판과 CPU 는 상관없다. 결과는 `iso/out/` 에 ISO, 체크섬, 들어 있는 패키지 목록으로 나온다. 디스크는 30GB 쯤 비어 있어야 하고, 받은 패키지와 컴파일한 것은 볼륨 `seonos-iso-cache` 에 남아 다음부터 빨라진다(`iso/build --clean` 으로 지운다).

## USB 에 굽기

ISO 를 USB 에 그대로 쓴다. **그 USB 에 있던 것은 모두 지워진다.**

- 어디서나: [balenaEtcher](https://etcher.balena.io), Fedora Media Writer, GNOME 디스크의 "디스크 이미지 복원"
- Windows 의 Rufus: 묻는 창이 나오면 **DD 이미지** 모드
- 터미널: `sudo dd if=seonOS-….iso of=/dev/sdX bs=4M conv=fsync status=progress` (`lsblk` 로 USB 이름을 꼭 확인)

시큐어 부트는 꺼야 한다. 부팅 프로그램에 마이크로소프트의 서명이 없다.

## 켜지는 기기

| ISO | 켜짐 | 안 켜짐 |
|---|---|---|
| x86_64 | 64비트 PC 와 인텔 맥. UEFI 와 옛 BIOS | 32비트 PC |
| aarch64 | UEFI 로 켜는 ARM 기기, 애플 실리콘 맥의 가상 머신(UTM, Parallels, VMware) | 애플 실리콘 맥에 직접, 라즈베리 파이처럼 전용 부팅 파일이 필요한 보드, 스냅드래곤 노트북 |

애플 실리콘 맥은 USB 로 다른 운영체제를 켜지 못한다. 보드와 스냅드래곤 노트북은 기기마다 다른 장치 정보(device tree)가 있어야 해서 이 ISO 하나로는 안 된다.

aarch64 의 바탕이 Arch Linux ARM 인 까닭: 패키지에 서명이 있고 모든 64비트 ARM 에서 돈다. Arch 쪽의 aarch64 포트는 아직 비공식이고 ARMv8.2 이상만 된다.

## 짜임새

```
iso/build              상자(컨테이너)를 만들고 그 안에서 inside.sh 를 돌린다
├── stage-pacman.sh    1. 믿을 서명 키(keys/)와 패키지 목록. 서명이 맞지 않는 패키지는 설치되지 않는다
├── stage-seonos.sh    2. seonOS 를 컴파일해 Arch 패키지로 (pkgbuild/)
├── stage-rootfs.sh    3. 패키지를 모아 켜지는 시스템 하나로
└── stage-image.sh     4. 압축하고 GRUB 을 얹어 ISO 로
packages/              들어가는 것과 까닭, 풀지 않는 것
pkgbuild/seonos        데스크탑. Arch 컴퓨터에서는 이 폴더에서 makepkg -si 로 바로 설치할 수도 있다
pkgbuild/seonos-base   설치한 컴퓨터의 기본 설정
pkgbuild/seonos-live   USB 에만 있는 것. 설치가 끝나면 통째로 지워진다
test/vm.py             가상 머신에서 켜고, 설치하고, 다시 켜 보기
../install/            디스크에 설치하는 프로그램 (루트). 화면과의 약속은 install/src/lib.rs
```

## 설치가 하는 일

1. **디스크 준비**: 지우고 설치하면 GPT 로 새로 나눈다(BIOS 부팅 자리, EFI 512MB, 나머지 ext4). 빈 공간에 설치하면 있던 파티션은 두고, 있던 EFI 파티션을 함께 쓴다
2. **파일 복사**: 켜져 있는 바로 그 시스템의 그림을 푼다. 인터넷이 필요 없다
3. **시동 설정**: USB 전용인 것을 지우고, 그 컴퓨터에 맞는 initramfs 와 GRUB. 다른 운영체제가 있으면 부팅 메뉴에 올린다
4. **사용자 설정**: 계정, 컴퓨터 이름, 테마, 연결해 둔 와이파이

막아 둔 것:

- 우리 ISO 로 켠 컴퓨터가 아니면 디스크를 보기만 하고 아무것도 바꾸지 않는다(`install/src/live.rs`). 개발하는 컴퓨터에서 실수로 실행해도 안전하다
- 켠 USB, 쓰이고 있는 디스크, 읽기 전용, 15GB 보다 작은 디스크는 고를 수 없다
- 고른 뒤에 디스크가 바뀌면(뽑고 다른 것을 꽂음, 다른 프로그램이 나눔) 시작하지 않는다
- 빈 공간에 설치하다 실패하면 만든 파티션을 지워 처음으로 돌려놓는다
- 비밀번호는 표준 입력으로만 오가고 기록에 남지 않는다

## 시험

```bash
sudo apt install qemu-system-x86 qemu-system-arm ovmf qemu-efi-aarch64 python3-pexpect
iso/test/vm.py iso/out/seonOS-….iso                    # 빈 디스크 → 재부팅 → 로그인 → 인터넷
iso/test/vm.py iso/out/seonOS-….iso --case beside      # Windows 처럼 나뉜 디스크의 빈 공간에
sudo iso/test/vm.py iso/out/seonOS-….iso --case fail   # 복사하다 디스크가 고장
iso/test/vm.py iso/out/seonOS-….iso --firmware bios    # 옛 방식 (x86_64)
```

`--display gl` 을 붙이면 화면을 바깥에서 그려 빨라진다(`qemu-system-gui libegl1 xvfb imagemagick` 필요). `-cpu max` 로 흉내 낸 x86_64 에서는 GTK4 앱의 글자가 비어 보이는데, 흉내의 문제고 옛 CPU 로 바꾸면 나온다.

ISO 는 손대지 않은 그대로 쓰고, 디스크는 파일로 만든 가상 디스크다.
