# 빌드에 쓰는 도구만 담은 상자. 호스트가 어떤 리눅스든, 어떤 CPU든 같게 돌게 한다
FROM ubuntu:26.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      pacman-package-manager makepkg arch-install-scripts fakeroot gnupg curl ca-certificates \
      clang lld llvm pkg-config git \
      qemu-user qemu-user-binfmt- xorriso squashfs-tools mtools dosfstools libarchive-tools zstd xz-utils \
      kmod udev file \
 && rm -rf /var/lib/apt/lists/*
# seonOS 를 빌드할 러스트. 판을 정해 두어 언제 빌드해도 같다
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
COPY rust-version extra-ca.cr[t] /tmp/
RUN if [ -s /tmp/extra-ca.crt ]; then cp /tmp/extra-ca.crt /usr/local/share/ca-certificates/ && update-ca-certificates; fi
ARG HTTPS_PROXY
RUN curl -fsSL "https://static.rust-lang.org/rustup/dist/$(uname -m)-unknown-linux-gnu/rustup-init" -o /tmp/rustup-init \
 && chmod +x /tmp/rustup-init \
 && /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain "$(cat /tmp/rust-version)" \
      --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu \
 && chmod -R a+rX /opt/rustup /opt/cargo
RUN useradd --create-home --uid 1000 builder 2>/dev/null || useradd --create-home builder
