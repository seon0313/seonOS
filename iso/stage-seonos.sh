# 2. seonOS 를 패키지로.
#
# 러스트는 이 상자의 것으로 교차 빌드하고, C 라이브러리는 그 아키텍처의 진짜 Arch 것(sysroot)에 잇는다.
# 그래서 결과가 Arch 에서 바로 만든 것과 같은 라이브러리를 찾고, 다른 CPU 라고 느리지 않다.

stage_seonos() {
  say "seonOS 빌드 ($REV)"
  local sys=$W/sysroot out=$W/repo cc=/work/cc-$arch t=${triple//-/_}
  mkdir -p "$sys/var/lib/pacman" "$out"
  # 여기 있는 프로그램은 실행하지 않고 라이브러리만 쓴다. 다른 CPU 면 훅이 실패했다고 나오는데 상관없다
  sed '/^\[seonos\]/,$d; /^NoExtract/d' "$conf" >"$W/sysroot.conf"
  pacman -Syu --noconfirm --needed --noscriptlet --config "$W/sysroot.conf" \
    -r "$sys" -b "$sys/var/lib/pacman" glibc gcc linux-api-headers libinput mesa libglvnd systemd-libs libxkbcommon wayland >"$W/sysroot.log" 2>&1 \
    || { tail -20 "$W/sysroot.log"; die "sysroot 를 만들지 못했다"; }

  printf '#!/bin/sh\nexec clang --target=%s --sysroot=%s "$@"\n' "$triple" "$sys" >"$cc"
  chmod +x "$cc"
  cat >"$W/env.sh" <<EOF
export CARGO_BUILD_TARGET=$triple CARGO_HOME=/work/cargo CARGO_TARGET_DIR=/work/target
export CC_$t=$cc AR_$t=llvm-ar CARGO_TARGET_${t^^}_LINKER=$cc CARGO_TARGET_${t^^}_RUSTFLAGS="-C link-arg=-fuse-ld=lld"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR=$sys PKG_CONFIG_LIBDIR=$sys/usr/lib/pkgconfig:$sys/usr/share/pkgconfig
export SEONOS_SRC=$W/src PKGDEST=$out PATH=$PATH RUSTUP_HOME=/opt/rustup
EOF
  { cat /etc/makepkg.conf; printf 'CARCH=%s\nCHOST=%s\nPKGEXT=.pkg.tar.zst\nPACKAGER="seonOS <iso/build>"\nCOMPRESSZST=(zstd -c -T0 -3 -)\n' "$arch" "$triple"; } >"$W/makepkg.conf"

  # 저장소는 읽기만 한다. 바뀐 파일만 옮겨서 cargo 가 다시 빌드할 것을 줄인다
  mkdir -p "$W/src"
  sync_tree /src "$W/src"
  rm -f "${out:?}"/*.pkg.tar.zst "${out:?}"/seonos.*
  chown -R builder: "$W/src" "$out" "$W/env.sh"; mkdir -p /work/target; chown builder: /work/cargo /work/target
  local p
  for p in seonos seonos-base seonos-live; do
    su builder -c "set -e; . $W/env.sh; cd $W/src/iso/pkgbuild/$p; makepkg -f --nodeps --config $W/makepkg.conf"
  done
  (cd "$out" && repo-add -q seonos.db.tar.gz ./*.pkg.tar.zst)
  ls -lh "$out"/*.pkg.tar.zst
}

sync_tree() { # $1 의 파일을 $2 로. 내용이 같으면 시각을 건드리지 않는다
  local list; list=$(mktemp)
  (cd "$1" && find . \( -path ./.git -o -path ./target -o -path ./iso/out \) -prune -o -type f -print) | sort >"$list"
  (cd "$2" && find . \( -path ./iso/pkgbuild/\*/pkg -o -path ./iso/pkgbuild/\*/src \) -prune -o -type f -print) | sort | comm -13 "$list" - | (cd "$2" && tr '\n' '\0' | xargs -0r rm -f)
  while IFS= read -r f; do
    cmp -s "$1/$f" "$2/$f" || { mkdir -p "$(dirname "$2/$f")"; cp "$1/$f" "$2/$f"; }
  done <"$list"
  rm -f "$list"
}
