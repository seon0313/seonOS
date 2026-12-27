# 1. 믿을 서명 키와 패키지 목록.
#
# 키 묶음은 미러에서 받지만, 믿는 것은 저장소의 iso/keys/<아키텍처>-trusted 에 지문이 적힌 키뿐이다.
# x86_64: https://archlinux.org/master-keys/  aarch64: https://archlinuxarm.org/about/package-signing

pacman_conf() { # 저장소 줄까지. $1 = 풀지 않을 것도 적을지
  echo "[options]"
  echo "Architecture = $arch"
  echo "SigLevel = Required DatabaseOptional"
  echo "ParallelDownloads = 5"
  [ "${1:-}" = skip ] && skip_list | sed 's/^/NoExtract = /'
  local r
  for r in "${repos[@]}"; do printf '\n[%s]\nServer = %s\n' "$r" "$server"; done
}

skip_list() { list /src/iso/packages/skip.txt; [ ! -e "/src/iso/packages/skip-$arch.txt" ] || list "/src/iso/packages/skip-$arch.txt"; }

stage_pacman() {
  say "서명 키와 패키지 목록"
  mkdir -p "$W/hooks"
  local gpg=$W/gnupg base=${server//\$arch/$arch} name
  if [ ! -e "$gpg/.done" ]; then
    rm -rf "${W:?}/gnupg" "${W:?}/keyring"; mkdir -p "$W/keyring"
    base=${base//\$repo/core}
    name=$(curl -fsSL "$base/" | grep -oE "$keyring-keyring-[0-9]+-[0-9]+-any\.pkg\.tar\.(zst|xz)" | sort -uV | tail -1)
    [ -n "$name" ] || die "$base 에서 $keyring-keyring 을 찾지 못했다"
    curl -fsSL "$base/$name" | bsdtar -xf - -C "$W/keyring" --strip-components 4 usr/share/pacman/keyrings
    cp "/src/iso/keys/$arch-trusted" "$W/keyring/$keyring-trusted"
    pacman-key --gpgdir "$gpg" --init
    pacman-key --gpgdir "$gpg" --populate-from "$W/keyring" --populate "$keyring" >/dev/null
    touch "$gpg/.done"
  fi
  # 바깥 목록은 iso/packages, 우리가 만든 패키지는 local
  { pacman_conf skip
    printf '\n[seonos]\nSigLevel = Optional TrustAll\nServer = file://%s/repo\n' "$W"
  } | sed "/^\[options\]/a GPGDir = $gpg\nCacheDir = /work/cache/$arch\nHookDir = $W/hooks\nDisableSandbox" >"$conf"
}
