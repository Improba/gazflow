# Reproduction on two disposable copies

The [preparer](cas.py) takes the public XML network and the derived steady-state point [scale40](../echelle40/README.md#audit-and-limits-of-the-proof). Use its file `rejeu.json` within the study bounds. The `result` field of `jour.json` provides the same point here. It is not necessary to re-run the 24 hours to compare the mixture.

The two reference sources in `back/crates/gazflow-core/src/quality` are prior to LU re-use. Verify them in a separate copy, with the same code remainder and the same `Cargo.lock`.

```sh
cd back/crates/gazflow-core/src/quality
sha256sum -c <<'END'
197fc784047bc0c4ab8ea7c8bb5b7342d6d24e01e11db7cfedca7384ecc81899  mixing.rs
75b6be381dde6915fbae76e7dc1102d3106e2f176ac47442b1df48512adb3bfd  transport.rs
END
```

In the backend container limited to two CPU cores without affinity, starting from `/app/back`, mount the reference under `/ref`, the candidate copy under `/app`, a new results directory under `/work`, the steady-state point under `/point.json`, and the corpus under `dat`. Keep the sources read-only and prepare the copies in the container's temporary space. The directory `target` must be on a writable volume. Use Python 3.11 or a more recent version. Generation writes no XML files into the repository.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/transient/c05/lu42
python3 -B "$lot/cas.py" dat/GasLib-4197-v1-20211129.net /point.json > /work/case.json
echo '02d77dda3432567707b7c6659c05b2717a1a385c3141a22a7692e030a419157d  /work/case.json' | sha256sum -c -
tmp=$(mktemp -d)
mkdir "$tmp/back"
cp -R Cargo.toml Cargo.lock crates "$tmp/back/"
ln -s /app/LICENSE "$tmp/LICENSE"
ln -s /app/docs "$tmp/docs"
cd "$tmp/back"
cp "$lot/essai.rs" crates/gazflow-core/tests/lu42.rs
export CARGO_TARGET_DIR=/app/back/target
for version in reference candidate
do
  src=/app
  if test "$version" = reference; then src=/ref; fi
  for unit in mixing transport
  do
    file="crates/gazflow-core/src/quality/$unit.rs"
    cp "$src/back/$file" "$file"
    touch "$file"
  done
  cargo test --offline --locked --profile validation -p gazflow-core --test lu42 --no-run
  bin=$(ls -t "$CARGO_TARGET_DIR"/validation/deps/lu42-* | grep -v '\.d$' | head -1)
  cp "$bin" "/work/$version"
done
python3 -B "$lot/compare.py" /work > /work/rapport.json
cargo test --offline --locked --profile validation -p gazflow-core --lib quality::mixing
cargo test --offline --locked --profile validation -p gazflow-core --test transient_transport --test transient_thermal_transport
```

The [comparison tool](compare.py) requires identical serialization of states and complete balances during warm-up, then the same SHA-256 fingerprint on every repetition. Timings depend on processor and load. Byte-for-byte reproduction may depend on the architecture and build toolchain. Binaries, network data and individual outputs remain outside the repository.
