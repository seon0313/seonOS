# 3. 켜지고 설치되는 시스템 하나. USB 로 켜는 것과 디스크에 설치되는 것이 같은 이것이다.
#
# 지우는 명령은 모두 ${root:?} 로 적는다: 값이 비면 멈추고, 이 상자의 /tmp 나 /var 를 지우지 않는다.

stage_rootfs() {
  say "시스템 만들기"
  root=$W/root
  emulate
  unmount_under "$root"
  rm -rf "${W:?}/root"; mkdir -p "$root/etc/pacman.d/hooks" "$root/boot"
  # 설치하는 동안 initramfs 를 만들지 않는다. USB 것은 아래에서, 디스크 것은 설치할 때 그 컴퓨터에 맞게
  ln -s /dev/null "$root/etc/pacman.d/hooks/90-mkinitcpio-install.hook"
  pacstrap -C "$conf" -c -G -M "$root" $(list /src/iso/packages/common.txt "/src/iso/packages/$arch.txt") seonos-base seonos-live \
    >"$W/pacstrap.log" 2>&1 || { grep -E '^error|error:' "$W/pacstrap.log" | tail -20; tail -5 "$W/pacstrap.log"; die "패키지를 설치하지 못했다"; }
  if grep -E 'error: command failed|execv' "$W/pacstrap.log"; then die "설치 뒤 처리(훅)가 실패했다"; fi
  rm "$root/etc/pacman.d/hooks/90-mkinitcpio-install.hook"; rmdir "$root/etc/pacman.d/hooks"

  configure
  live_initramfs
  shrink
  [ -z "$(findmnt -rno TARGET | grep "^$root/" || true)" ] || die "$root 아래에 마운트가 남았다"
}

configure() {
  # 말과 시각
  printf 'ko_KR.UTF-8 UTF-8\nen_US.UTF-8 UTF-8\n' >"$root/etc/locale.gen"
  in_root locale-gen >/dev/null
  echo 'LANG=ko_KR.UTF-8' >"$root/etc/locale.conf"
  echo 'KEYMAP=us' >"$root/etc/vconsole.conf"
  ln -sf /usr/share/zoneinfo/Asia/Seoul "$root/etc/localtime"
  echo seonos >"$root/etc/hostname"
  ln -sf ../usr/share/seonos/os-release "$root/etc/os-release"

  # 업데이트해도 우리가 정한 것이 남게. 나머지는 배포판의 pacman.conf 그대로 (서명 확인 포함)
  { echo; echo "# seonOS: 크기를 줄이려고 풀지 않는 것 (iso/packages/skip*.txt)"
    skip_list | sed 's/^/NoExtract = /'
    echo "NoUpgrade = etc/os-release"; } >"$W/skip.conf"
  sed -i "/^\[options\]/r $W/skip.conf" "$root/etc/pacman.conf"
  sed -i 's/^#Color$/Color/' "$root/etc/pacman.conf"
  if [ "$arch" = x86_64 ]; then
    printf '# 가까운 미러로 이어 준다\nServer = https://geo.mirror.pkgbuild.com/$repo/os/$arch\nServer = https://fastly.mirror.pkgbuild.com/$repo/os/$arch\n' >"$root/etc/pacman.d/mirrorlist"
  fi

  # 부팅. 커널 이름을 두 아키텍처에서 같게 해 GRUB 이 찾게 한다
  if [ "$arch" = x86_64 ]; then
    install -Dm644 "$root"/usr/lib/modules/*/vmlinuz "$root/boot/vmlinuz-linux"
    # 디스크를 다른 컴퓨터로 옮기거나 드라이버가 바뀌어도 켜지는 예비 (GRUB 의 고급 메뉴)
    sed "s/%PKGBASE%/linux/g; s/^PRESETS=.*/PRESETS=('default' 'fallback')/; /^#PRESETS/d
         s/^#fallback_image/fallback_image/; s/^#fallback_options=.*/fallback_options=\"-S autodetect,kms\"/" \
      "$root/usr/share/mkinitcpio/hook.preset" >"$root/etc/mkinitcpio.d/linux.preset"
  else
    ln -s Image "$root/boot/vmlinuz-linux"
  fi
  sed -i 's/^GRUB_DISTRIBUTOR=.*/GRUB_DISTRIBUTOR="seonOS"/
          s/^GRUB_CMDLINE_LINUX_DEFAULT=.*/GRUB_CMDLINE_LINUX_DEFAULT="quiet loglevel=3"/
          s/^#\?GRUB_DISABLE_OS_PROBER=.*/GRUB_DISABLE_OS_PROBER=false/' "$root/etc/default/grub"
  grep -q '^GRUB_DISABLE_OS_PROBER=false' "$root/etc/default/grub" || echo 'GRUB_DISABLE_OS_PROBER=false' >>"$root/etc/default/grub"

  systemctl --root="$root" -q enable NetworkManager bluetooth systemd-timesyncd fstrim.timer seon-login seonos-keyring
  systemctl --root="$root" -q set-default graphical.target
  systemctl --root="$root" -q --global enable pipewire.socket pipewire-pulse.socket wireplumber
  # 와이파이가 없어도 부팅이 기다리지 않게
  systemctl --root="$root" -q disable NetworkManager-wait-online 2>/dev/null || true
  in_root passwd -l root >/dev/null
}

live_initramfs() {
  say "USB 로 켜는 initramfs"
  kver=$(basename "$(dirname "$root"/usr/lib/modules/*/modules.order)")
  in_root mkinitcpio -c /usr/share/seonos-live/mkinitcpio.conf -k "$kver" -g /boot/initramfs-live.img >"$W/initramfs.log" 2>&1 \
    || { tail -20 "$W/initramfs.log"; die "initramfs 를 만들지 못했다"; }
  if grep '==> ERROR' "$W/initramfs.log"; then die "initramfs 가 온전하지 않다"; fi
  mv "$root/boot/initramfs-live.img" "$W/initramfs-live.img"
}

shrink() {
  rm -rf "${root:?}/var/cache/pacman/pkg" "${root:?}/var/log/pacman.log" "${root:?}/etc/pacman.d/gnupg" "${root:?}/root/.gnupg"
  mkdir -p "$root/var/cache/pacman/pkg"
  # 컴퓨터마다 달라야 하는 것
  echo uninitialized >"$root/etc/machine-id"
  rm -f "${root:?}/var/lib/systemd/random-seed" "${root:?}/etc/resolv.conf"
  # 무엇이 들어 있는지: 이름, 판, 풀었을 때 크기
  pacman --config "$conf" -r "$root" -b "$root/var/lib/pacman" -Qi | awk -F' : ' '/^Name/{n=$2} /^Version/{v=$2} /^Installed Size/{print n, v, $2}' >"$W/packages.txt"
}
