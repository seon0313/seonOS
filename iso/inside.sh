#!/usr/bin/env bash
# 상자 안에서 도는 부분 (iso/build 가 부른다). 아키텍처마다 단계별로, 끝낸 단계의 결과를 /work 에 남긴다.
set -euo pipefail
export LC_ALL=C.UTF-8
[ "$(id -u)" = 0 ] && [ -d /src/iso ] && [ -d /work ] || { echo "iso/build 로 실행해야 한다" >&2; exit 1; }
source /src/iso/lib.sh
for stage in pacman seonos rootfs image; do source "/src/iso/stage-$stage.sh"; done

for arch in "$@"; do
  setup "$arch"
  stage_pacman
  stage_seonos
  stage_rootfs
  stage_image
done
