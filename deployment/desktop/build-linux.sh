#!/usr/bin/env bash
# Construit le .deb et l'AppImage dans un conteneur Ubuntu 22.04.
# Résultat dans desktop/dist/. Les caches vivent dans deux volumes Docker.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
docker build -t gazflow-desktop-build "$root/deployment/desktop"
docker run --rm --init \
  -v "$root:/repo" \
  -v gazflow-desktop-cargo:/usr/local/cargo/registry \
  -v gazflow-desktop-target:/target \
  -e GAZFLOW_BUILD_REVISION="${GAZFLOW_BUILD_REVISION:-$(git -C "$root" rev-parse HEAD)}" \
  -e CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}" \
  -e CARGO_BUILD_TARGET_DIR=/target \
  -e OWNER="$(id -u):$(id -g)" \
  gazflow-desktop-build bash -c '
    trap "chown -R $OWNER /repo/desktop /repo/front" EXIT
    python3 deployment/desktop/build.py "$@"
  ' build "$@"
