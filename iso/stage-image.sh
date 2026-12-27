# 4. 시스템을 압축하고 부팅되는 ISO 로.
#
# x86_64: BIOS 와 UEFI, CD 와 USB 어느 쪽으로도 켜진다. aarch64: UEFI.
# 부팅 메뉴는 둘 다 GRUB 이고, 읽는 메뉴 파일도 같다 (iso/boot/grub.cfg).

stage_image() {
  say "ISO 만들기"
  local iso=$W/iso date out uuid
  date=$(date -u -d "@$SOURCE_DATE_EPOCH" +%Y%m%d)
  # archiso 훅이 켠 USB 를 찾는 표식. ISO 의 UUID 와 같다
  uuid=$(date -u +%Y-%m-%d-%H-%M-%S-00)
  out=/out/seonOS-$date-$arch.iso
  rm -rf "${W:?}/iso"; mkdir -p "$iso/boot/grub/fonts" "$iso/seonos/$arch"

  # zstd 는 xz 보다 조금 크지만 훨씬 빨리 풀려서 USB 로 쓸 때도 가볍다.
  # Arch Linux ARM 의 커널(7.4)은 zstd 로 압축한 squashfs 를 읽지 못해서 거기서만 xz
  local pack=(-comp zstd -Xcompression-level "${ZSTD_LEVEL:-19}")
  [ "$arch" = aarch64 ] && pack=(-comp xz)
  # 임시 폴더 안의 것은 빼고, 폴더 자체는 권한 그대로 둔다
  mksquashfs "$root" "$iso/seonos/$arch/airootfs.sfs" -noappend -quiet -no-progress "${pack[@]}" -b 1M \
    -wildcards -e 'proc/*' 'sys/*' 'dev/*' 'run/*' 'tmp/*' 'var/tmp/*'
  (cd "$iso/seonos/$arch" && sha512sum airootfs.sfs >airootfs.sha512)
  cp -L "$root/boot/$image_kernel" "$iso/boot/vmlinuz"
  cp "$W/initramfs-live.img" "$iso/boot/initramfs.img"
  touch "$iso/boot/$uuid.uuid"
  cp "$root/usr/share/grub/unicode.pf2" "$iso/boot/grub/fonts/"
  sed "s/@UUID@/$uuid/g" /src/iso/boot/grub.cfg >"$iso/boot/grub/grub.cfg"
  cp "$W/packages.txt" "$iso/seonos/packages.txt"

  # GRUB 은 자기가 어디 있는지 모르므로, 안에 넣은 짧은 설정이 표식으로 ISO 를 찾는다
  local g=$root/var/tmp/grub
  mkdir -p "$g"
  printf 'search --no-floppy --set=root --file /boot/%s.uuid\nset prefix=($root)/boot/grub\nconfigfile ($root)/boot/grub/grub.cfg\n' "$uuid" >"$g/early.cfg"
  local modules="part_gpt part_msdos fat iso9660 udf normal configfile search search_fs_file linux boot echo test sleep reboot halt all_video gfxterm font png minicmd true regexp"
  local efi=x86_64-efi name=BOOTX64.EFI
  [ "$arch" = aarch64 ] && { efi=arm64-efi; name=BOOTAA64.EFI; }
  in_root grub-mkimage -O $efi -o /var/tmp/grub/$name -p /boot/grub -c /var/tmp/grub/early.cfg $modules efi_gop
  local fat=$W/efi.img
  rm -f "$fat"; mkfs.fat -C -n SEONOS_EFI "$fat" $(( $(stat -c %s "$g/$name") / 1024 + 4096 )) >/dev/null
  mmd -i "$fat" ::/EFI ::/EFI/BOOT
  mcopy -i "$fat" "$g/$name" ::/EFI/BOOT/

  local bios=()
  if [ "$arch" = x86_64 ]; then
    in_root grub-mkimage -O i386-pc-eltorito -o /var/tmp/grub/eltorito.img -p /boot/grub -c /var/tmp/grub/early.cfg $modules biosdisk
    cp "$g/eltorito.img" "$iso/boot/grub/eltorito.img"
    bios=(--grub2-mbr "$root/usr/lib/grub/i386-pc/boot_hybrid.img"
          -b boot/grub/eltorito.img -no-emul-boot -boot-load-size 4 -boot-info-table --grub2-boot-info -eltorito-alt-boot)
  fi
  xorriso -as mkisofs -iso-level 3 -r -J -joliet-long -V SEONOS --modification-date="${uuid//-/}" \
    -partition_offset 16 "${bios[@]}" \
    -append_partition 2 C12A7328-F81F-11D2-BA4B-00A0C93EC93B "$fat" -appended_part_as_gpt \
    -e --interval:appended_partition_2:all:: -no-emul-boot \
    -o "$out.part" "$iso" 2>"$W/xorriso.log" || { tail "$W/xorriso.log"; die "ISO 를 만들지 못했다"; }
  mv "$out.part" "$out"
  (cd /out && sha256sum "$(basename "$out")" >"$(basename "$out").sha256")
  cp "$W/packages.txt" "/out/seonOS-$date-$arch.packages.txt"
  chown "$OWNER" "/out/seonOS-$date-$arch".*
  ls -lh "$out"
}
