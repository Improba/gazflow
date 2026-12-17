#!/bin/sh
# From the back workspace in an already reserved, isolated Linux Docker cgroup.
set -eu
out=${1:?Use a new absolute output directory}
case "$out" in /*) ;; *) exit 2 ;; esac
mkdir "$out"
export RAYON_NUM_THREADS=1 OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
export CARGO_BUILD_JOBS=1
rustc -Vv > "$out/rustc.txt"
sha256sum crates/gazflow-core/examples/b13_simd.rs > "$out/source.sha256"
build() {
    label=$1
    shift
    cargo rustc --release --locked --offline -p gazflow-core --example b13_simd -- \
        -Ccodegen-units=1 "$@" "--emit=llvm-ir=$out/$label.ll,asm=$out/$label.s,link"
    cp "${CARGO_TARGET_DIR:-target}/release/examples/b13_simd" "$out/$label"
}
build scalar -Cno-vectorize-loops -Cno-vectorize-slp
build auto
sha256sum --check "$out/source.sha256"
python3 -B "$(dirname "$0")/verify.py" "$out" --measure
