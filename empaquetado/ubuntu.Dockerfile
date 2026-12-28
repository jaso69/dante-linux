# Lo necesario para compilar PatchRed y su .deb (lo usa scripts/deb.sh).
# El Rust de Ubuntu 26.04 es el 1.93 y egui pide el 1.95: se pone con rustup.
ARG VERSION=26.04
FROM docker.io/library/ubuntu:${VERSION}
ENV RUSTUP_HOME=/opt/rustup RUSTUP_TOOLCHAIN=1.95.0
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      rustup gcc libc6-dev dpkg-dev python3 ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && rustup toolchain install 1.95.0 --profile minimal && chmod -R a+rX /opt/rustup && cargo --version
