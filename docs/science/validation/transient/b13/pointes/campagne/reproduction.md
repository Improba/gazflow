# Replay the GasLib-135 campaign

[Protocol before launch](plan.json) · [D14 benchmark correction](lanceur.patch) · [Calculation launcher](campagne.py) · [Source verification](sources.py) · [Output check B13](controle.py)

## Sources and image

Prepare a copy of revision `13c25531a37abe0ff63b438ac04811d2e6180b25` and the GasLib data according to the [D14 protocol](../../../../benchmarks/d14-full-networks/README.md). The results directory must be new and dedicated to the campaign within the container. The following commands assume that `src` designates the copy, `out` the results directory, and `support` the documentary directory. Execute these preparation commands from the Git repository containing the revision.

```sh
D=docs/science/validation/benchmarks/d14-full-networks
BENCH=back/crates/gazflow-io/benches/d14_full_networks.rs
cp "$support/plan.json" "$support/campagne.py" "$support/sources.py" "$out/"
python3 -B "$out/sources.py" "$src" > "$out/sources.json"
patch --fuzz=0 -o "$out/d14-proof.rs" "$src/$BENCH" < "$support/lanceur.patch"
python3 -B "$src/$D/measure_d14.py" host --shared > "$out/host.json"
docker image inspect gazsim-back:latest --format '{{.Id}}' > "$out/image.txt"
```

The container uses the corpus in `$src/back/dat`, the caches from the [D14 benchmark](../../../../benchmarks/d14-full-networks/README.md), and a writable directory `$out`. The program monitors a two-CPU quota and inherits the host's affinity settings. Update the dates of both libraries in the copy to enable compilation, even if the Cargo volume already contains artifacts.

```sh
find "$src/back/crates/gazflow-core" "$src/back/crates/gazflow-io" \
  -type f -name '*.rs' -exec touch {} +
GAZFLOW_CPU_HOST_CAPACITY=$(python3 -c '
import json, sys
host = json.load(sys.stdin)
print(min([len(host["cores"]), *host["quotas"]]))
' < "$out/host.json")
export GAZFLOW_CPU_HOST_CAPACITY
docker run --rm --cpus=2 --memory=6g --network none \
  -v "$src/back:/app/back:ro" -v "$src/docs:/app/docs:ro" \
  -v "$src/scripts:/app/scripts:ro" -v "$src/LICENSE:/app/LICENSE:ro" \
  -v "$src/front/src/fixtures:/app/front/src/fixtures:ro" \
  -v "$out:/results" -v "$out/d14-proof.rs:/app/$BENCH:ro" \
  -v gazsim_cargo-registry:/usr/local/cargo/registry \
  -v gazsim_cargo-git:/usr/local/cargo/git \
  -v gazsim_b14active-target:/app/back/target \
  -w /app/back -e CARGO_HOME=/usr/local/cargo -e CARGO_NET_OFFLINE=true -e CI=1 \
  -e GAZFLOW_CPU_HOST_CAPACITY -e GAZFLOW_CPU_SHARE=1 -e GAZFLOW_CPU_QUOTA=2 \
  -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1 \
  -e RAYON_NUM_THREADS=2 -e CARGO_BUILD_JOBS=2 -e RUST_TEST_THREADS=1 \
  -e GAZFLOW_MAX_CONCURRENT_SIMULATIONS=1 -e TOKIO_WORKER_THREADS=2 \
  gazsim-back:latest bash -eu -c '
    E=docs/science/validation/transient/b13
    D=docs/science/validation/benchmarks/d14-full-networks
    export PYTHONPATH="/app/$E:/app/$D"
    read -r quota period </sys/fs/cgroup/cpu.max
    test "$quota" = "$((2*period))"
    cargo bench --locked -p gazflow-io --features nlp-ipopt \
      --bench d14_full_networks --no-run --message-format=json \
      > /results/build.jsonl 2> /results/build.log
    python3 -B /results/campagne.py extract
    python3 -B /results/campagne.py run
  '
```

The launcher preserves each attempt, including warm-ups and rejections, under `runs/<pointe>/<bras>/`. `samples.json` contains pressures, flow rates, and linepacks at the end of each accepted step when the engine produces a series. `record.json`, `stderr.log`, and `meta.json` retain the diagnosis, output status, timing, and fingerprints. The benchmark separately tracks a historical threshold of 2 s. Its output status can therefore be 1 even for a full day that satisfies numerical thresholds.

## Re-read the exports

With Python 3.11 or higher on the host, from the same Git repository.

```sh
PYTHONPATH="$src/$D" python3 -B "$support/controle.py" "$out" > "$out/relecture.json"
```

The check restores all attempts in JSON, identifies maxima, and returns 1 if a branch is missing or if a calculation fails to meet thresholds B13. A replay compares trajectory fingerprints and deviations over the common 24-hour period. Durations may vary with node load.
