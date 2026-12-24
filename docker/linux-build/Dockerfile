# The Linux a Mac makes Linux's installers in, for arm64 and for x64.
#
#   npm run app:release:linux:arm64     builds this image for arm64 and runs the release in it, on a Mac
#   npm run app:release:linux:x64       the same for x64, under Rosetta; npm run app:release:all runs both
#
# Ubuntu 24.04 with what `npm run app:release` needs there: the libraries `scripts/checks/machine.mjs`
# asks for, as `scripts/vm/prepare-linux.sh` installs them in a guest, Node.js, and rustup's installer.
# On Apple silicon the x64 image runs under Rosetta. The release runs in it as `builder`, and the
# tree, the toolchain `rust-toolchain.toml` pins, the caches and the build itself live in a volume
# mounted at /build, one for each processor: the image holds only the system, and a second run builds
# only what changed. Nothing secret is in it: the Google client reaches a build on its standard input.
#
# Ubuntu's image by its digest, the index that names it for both processors, so a tag moved under it
# changes nothing here. `docker buildx imagetools inspect ubuntu:24.04` prints the digest of a newer
# one, which comes in by hand once it has been public for seven days, as a crate's new version does.
FROM ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09

ARG DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
  && apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl file patchelf pkg-config xz-utils \
    libayatana-appindicator3-dev libgtk-3-dev librsvg2-dev libsoup-3.0-dev libssl-dev libwebkit2gtk-4.1-dev \
  && rm -rf /var/lib/apt/lists/*

# Node.js, the newest 22 when the image is built, refused unless it matches the digest nodejs.org
# publishes beside it.
RUN set -eu; \
  case "$(dpkg --print-architecture)" in amd64) node=x64 ;; arm64) node=arm64 ;; *) exit 1 ;; esac; \
  cd /tmp; \
  curl -fsSLO https://nodejs.org/dist/latest-v22.x/SHASUMS256.txt; \
  file=$(grep -o "node-v[0-9.]*-linux-$node\.tar\.xz" SHASUMS256.txt | head -n 1); \
  curl -fsSLO "https://nodejs.org/dist/latest-v22.x/$file"; \
  grep " $file\$" SHASUMS256.txt | sha256sum -c --quiet -; \
  tar -xJf "$file" -C /usr/local --strip-components=1 --no-same-owner; \
  rm "$file" SHASUMS256.txt /usr/local/CHANGELOG.md /usr/local/LICENSE /usr/local/README.md; \
  node --version

# rustup's installer, refused unless it matches the digest published beside it. The toolchain is
# installed into the volume when a release first runs there, from the tree's own rust-toolchain.toml.
RUN set -eu; \
  url="https://static.rust-lang.org/rustup/dist/$(uname -m)-unknown-linux-gnu/rustup-init"; \
  curl -fsSLo /usr/local/bin/rustup-init "$url"; \
  echo "$(curl -fsSL "$url.sha256" | cut -d ' ' -f 1)  /usr/local/bin/rustup-init" | sha256sum -c --quiet -; \
  chmod 755 /usr/local/bin/rustup-init

# AppImage's tools are AppImages themselves, and a container has no FUSE to mount them with, so they
# unpack themselves and run from there.
RUN useradd --create-home --shell /bin/bash builder \
  && mkdir -p /build/tree \
  && chown -R builder:builder /build
USER builder
ENV CARGO_HOME=/build/cargo \
  RUSTUP_HOME=/build/rustup \
  XDG_CACHE_HOME=/build/cache \
  npm_config_cache=/build/npm \
  APPIMAGE_EXTRACT_AND_RUN=1 \
  PATH=/build/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
WORKDIR /build/tree
