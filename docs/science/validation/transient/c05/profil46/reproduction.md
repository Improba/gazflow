# Measurement of a full day

Use the [steady-state preparation](../echelle40/README.md#reproduction) until the creation of file `amorce-intermediaire.json`. Keep `$OUT` and the local corpus. Prepare a temporary copy of revision `ac75ff5` from the repository root. The [patch](mesurer.patch) is used only for this profiling. It consumes the `d14-timings` counters from each attempt, including rejections. The fingerprint of the intermediate initialization values, printed by `amorce.py`, equals `f48c60dfdfed34512949fe86bdf11c1e5ed9322cf9c8d0c199568df87adbf957`.

```sh
set -eu
d=docs/science/validation/transient/c05/profil46
tmp=$(mktemp -d)
git archive ac75ff5 back docs LICENSE | tar -x -C "$tmp"
git -C "$tmp" apply "$PWD/$d/mesurer.patch"
cp -R "$d" "$tmp/$d"
mkdir -p "$tmp/back/dat" "$tmp/back/target"
```

In the backend container limited to two shared CPU cores and 6 GiB of memory, mount `$tmp` read-only under `/app`, the corpus read-only under `/app/back/dat`, an writable volume under `/app/back/target`, pre-prepared Cargo caches and `$OUT` under `/preuve`. The profile uses Python 3.11 or a more recent version. Execute from `/app/back`.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 OMP_NUM_THREADS=1
cargo build --offline --locked --release -p gazflow-io --example echelle40 --features d14-timings
c=/app/docs/science/validation/transient/c05
p=$c/pilotage42
target/release/examples/echelle40 "$c/echelle40/commandes.json" \
  /preuve/amorce-intermediaire.json /preuve/run.json "$c/echelle40/bornes.json" \
  jour "$p/commandes.json" 2>/preuve/run.log
python3 -B "$p/stocks.py" /preuve/run.json
python3 -B "$p/bilan.py" --stock-compense dat /preuve/run.json "$p/commandes.json" \
  --verdict > /preuve/bilan.json
python3 -B "$c/profil46/profil.py" /preuve/run.log /preuve/run.json > /preuve/rapport.json
```

The [reader](profil.py) checks the public fingerprint after neutralizing duration and memory overhead, then verifies the sequence of attempts, reasons, stages, and step ends. The log provides call couples (number of calls, nanoseconds) on the calling thread. The report converts them into seconds. The duration of each attempt covers `study.trial`, excluding journal line writing and result observation. Integration also includes these costs and inter-attempt controls.

Durations are inclusive. Operations `newton_*` are included in `newton_total`. Transport includes fixed-flow advances (`advance`), which encompass intervals until the next front or due date (`front`) and inventories. Each interval performs a mixing, exchanges, and movements. An additional mixing concludes each advance. Thus, `mix_total` overlaps with `front`. It includes resolution (`mix_fields`) and composition restitution with balance control (`mix_check`). The prefixed linear operations `transport_` are included in `mix_fields` for this isothermal case without origin tracking.
