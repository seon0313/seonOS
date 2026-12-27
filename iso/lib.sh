# 여러 단계가 함께 쓰는 것.

say() { printf '\n\033[1m==> [%s] %s\033[0m\n' "$arch" "$*"; }
die() { echo "[$arch] $*" >&2; exit 1; }
# 목록 파일에서 # 뒤와 빈 줄을 뺀다
list() { sed 's/[[:space:]]*#.*//; /^[[:space:]]*$/d' "$@"; }

setup() {
  arch=$1
  W=/work/$arch
  mkdir -p "$W" /work/cache/"$arch" /work/cargo
  conf=$W/pacman.conf
  case $arch in
    x86_64)
      triple=x86_64-unknown-linux-gnu; image_kernel=vmlinuz-linux
      server="${MIRROR_X86:-https://geo.mirror.pkgbuild.com}/\$repo/os/\$arch"
      keyring=archlinux; repos=(core extra) ;;
    aarch64)
      triple=aarch64-unknown-linux-gnu; image_kernel=Image
      server="${MIRROR_ARM:-https://ca.us.mirror.archlinuxarm.org}/\$arch/\$repo"
      keyring=archlinuxarm; repos=(core extra alarm aur) ;;
  esac
}

# 다른 CPU 의 패키지를 설치할 때 그 안의 프로그램(훅)을 돌리기 위한 것
emulate() {
  [ "$arch" = "$(uname -m)" ] && return
  local dir=/proc/sys/fs/binfmt_misc
  [ -e $dir/register ] || mount -t binfmt_misc none $dir
  [ -e "$dir/seonos-$arch" ] && return
  local magic mask any='\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff'
  case $arch in
    aarch64) magic='\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xb7\x00' ;;
    x86_64) magic='\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x3e\x00' ;;
  esac
  # F: 프로그램을 지금 열어 두어 chroot 안에서도 찾는다. C, O 는 sudo 같은 setuid 프로그램을 위해
  printf '%s' ":seonos-$arch:M::$magic:$any:/usr/bin/qemu-$arch:FCO" >$dir/register
}

unmount_under() { # 이 폴더 아래에 남은 마운트를 안쪽부터 푼다
  local m
  findmnt -rno TARGET | awk -v d="$1/" 'index($0, d) == 1' | sort -r | while read -r m; do umount -l "$m"; done
}

in_root() { arch-chroot "$root" "$@"; }
