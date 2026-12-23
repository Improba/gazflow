# Construit l'application Linux. La glibc 2.35 d'Ubuntu 22.04 fixe la plus
# ancienne distribution prise en charge (Ubuntu 22.04, Debian 12).
FROM node:20-bookworm-slim AS node

FROM ubuntu:22.04
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl file git patchelf pkg-config python3 wget xdg-utils \
    coinor-libipopt-dev libblas-dev liblapack-dev \
    libwebkit2gtk-4.1-dev librsvg2-dev libssl-dev \
    && rm -rf /var/lib/apt/lists/*
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.88.0 -c clippy,rustfmt \
    && rustup toolchain install 1.95.0 --profile minimal -c clippy,rustfmt
# Les outils AppImage s'extraient au lieu de monter un système FUSE.
ENV APPIMAGE_EXTRACT_AND_RUN=1
WORKDIR /repo
