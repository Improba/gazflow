# D05 · Alarms on isolated synthetic benchmark

The `gazflow_study::incidents` module processes a causal replay at fixed cadence with an archived nominal forecast, two redundant pressure measurements, and, for each section, the mean flow rates over the elapsed interval and the inventory at its end. The `diagnose_d05` example reads local files. Measurements carry an absolute error bound. The time step duration, thresholds, and number of confirmations come from [fixed protocol](incidents-d05-protocole.json).

The [R14 fault and ambiguity resolution reference case](r14-horloge.md) separately measures a masked loss, a false alarm, and a delayed detection at 300 s. The 627 reserved intervals retain their initial score.

## Diagnostic rules

- A drift is signaled after two consecutive errors of the same sign between the two pressures, exceeding the sum of the bounds and 120 Pa. The nominal forecast identifies the disagreement when only one measurement is outside its band. Otherwise, both paths remain candidates. A common pressure variation across both paths is compatible with a change in operating mode.
- A simulated loss is signaled after two consecutive positive residuals on the same section. The residual is the incoming flow minus the outgoing flow minus the inventory change divided by the time step duration. Its half-width adds the bounds of the two flows and the two inventories divided by the time step duration. The lower bound must exceed 0.30 kg/s. Any section absent or whose upper bound exceeds the threshold remains a candidate. A unique localization requires only one candidate. These sets describe the resolution enabled by the benchmark signals.
- A missing input is detected at the first time step. Two consecutive time steps with at least one missing input trigger an unavailability alarm. Other diagnostics continue where their inputs remain sufficient. A nominal cycle that is unavailable renders all balances and the pressure pair unusable. Restarting a balance requires two successive valid inventories. Observability and alarms are published at each time step. The timestamped confirmation is the effective emission time.

The diagnostic rejects a non-contiguous time interval, a change in section list, a finite value, or a reference issued at the same instant as the observed point or after it. Provide an explicit time window during a gap with a null reference or observation. The clock is in milliseconds UTC. Pressures are absolute and flows are positive in the section reference direction.

`CycleEvidence::from_report` accepts an exact point of the requested variant within a complete D04 window. The cycle must be fresh, eligible, completed within its budget, and already available at the time of the point. Each window retains its own fingerprint and coverage bounds. The main benchmark uses a separately calculated synthetic reference. The interoperability test replays the D04 pipe unchanged and applies the adapter to its reports.

## Corpus and notation method

The generator prefixes each trajectory with its initial inventory and then prescribes the upstream delivery, storage increments, and additional withdrawals with annotations. Its continuity propagates upstream flows toward downstream. Redundant pressures receive independent perturbations and the announced drift. Input removals are pre-defined. The three development trajectories and ten reserved trajectories use distinct seeds. Correlated windows remain within their original trajectory.

The [fingerprints fixed](incidents-d05-empreintes.json) attest to observation files, annotation files, and thresholds prior to the first diagnostic calculation. The detector opens observation and threshold files. The scorer then accesses annotations and verifies their fingerprints as well as those declared by the diagnostic. The scorer also requires all rejections from the same partition and the complete temporal grid of each trajectory, including normal periods. A continuous alarm is counted once. Its first emission must belong to the annotated interval of the same type and same rejection. The matching is one-to-one. Events entirely masked remain counted in the recall. The false positive rate per slot uses time slots outside the annotated interval of the considered type. Delays and locations use the first emission of matched events.

## Reserved results

| Operating mode | Time slots | Detected drifts | Detected unavailability events | Detected losses | Locations of unique and ambiguous loss events | False alarms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Steady state | 241 | 1/1 | 1/1 | 2/3 | 1 / 1 | 0 |
| Transition | 193 | 1/1 | 2/2 | 1/2 | 1 / 0 | 0 |
| Peak | 193 | 1/1 | 2/2 | 2/2 | 1 / 1 | 0 |
| Total | 627 | 3/3 | 5/5 | 5/7 | 3 / 2 | 0 |

Detected loss events and outages trigger at 60 s. The three drifts trigger at 180, 180 and 300 s. Both ambiguous localization sets contain two sections each, including the annotated section. The two missed losses are a small additional withdrawal of 0.13 kg/s and an event completely masked by the cycle outage. The pressure pair is unobservable in 0, 29 and 8 time slots in the steady, transition and peak regimes. For the upstream section, the balance is unobservable in 4, 21 and 27 slots respectively, including initialization. The detailed score retains the ranges for every section.

The nine predefined criteria are satisfied. The two reserved rejections yield identical diagnostics byte for byte. Test R14 achieves 0.5 precision and 0.5 recall on its reference of two events and one false alarm. Among the 15 real D04 cycles replayed, the adapter accepts nine nominal references at +60 s. At +59.999 s, no exact reference exists. The [machine summary](incidents-d05-resultats.json) fixes the counts and fingerprints of evidence.

## Reproduce

In the backend container, starting from `/app/back`, the automated check compares the two replays against their respective fingerprints, then verifies coverage, the nine criteria, and the published metrics for each operating mode. Observations and reserved truth are recreated in a temporary directory.

```sh
cargo build --locked -p gazflow-study --example diagnose_d05
python3 -B ../scripts/incidents-d05/verify_holdout.py target/debug/examples/diagnose_d05
```

From the mirror root, generate inputs into a new directory and compare their manifest against versioned fingerprints. The Python audit runs offline.

```bash
export PYTHONDONTWRITEBYTECODE=1
python3 -m unittest discover -s scripts/incidents-d05 -v
python3 scripts/incidents-d05/generate.py docs/testing/incidents-d05-protocole.json preuves-rejeu
cmp preuves-rejeu/manifest.json docs/testing/incidents-d05-empreintes.json
```

In the local image `gazsim-back:latest` without network, mirror under `/app`, the dependency caches `gazsim_cargo-registry` and `gazsim_cargo-git`, and the dedicated target `gazsim_d05-target`. From `/app/back`, with `CARGO_TARGET_DIR=/target` and `OMP_NUM_THREADS=1`:

```bash
cargo test --offline --locked -j 3 -p gazflow-study
cargo build --offline --locked -j 3 -p gazflow-study --example diagnose_d05 --example estimate_d02 --example anticipate_d04
r=/app/preuves-rejeu
"$CARGO_TARGET_DIR/debug/examples/diagnose_d05" replay "$r/holdout-observations.json" "$r/thresholds.json" > "$r/holdout-diagnoses.json"
"$CARGO_TARGET_DIR/debug/examples/estimate_d02" prepare "$r/d02"
"$CARGO_TARGET_DIR/debug/examples/anticipate_d04" "$r/d02/observations.json" "$r/d04" 108600000
"$CARGO_TARGET_DIR/debug/examples/diagnose_d05" project-cycles "$r/d04/cycles" nominal 60000 > "$r/d04-projections.json"
```

From the mirror root, record the reserved diagnostics and consult the verdict.

```bash
python3 scripts/incidents-d05/score.py docs/testing/incidents-d05-protocole.json \
  preuves-rejeu/holdout-truth.json preuves-rejeu/holdout-diagnoses.json \
  preuves-rejeu/holdout-score.json --holdout docs/testing/incidents-d05-empreintes.json
```

## Domain

The represented leak is an additional drawdown prescribed in a fictitious chain of three volumes. The generator and detector share the mass conservation relationship, with bounded noise and a controlled reference pressure. The campaign establishes the diagnostic and scorer behavior within this framework. It leaves open the model error, the reconstructed inventory uncertainty, long-term correlations, simultaneous events of the same type, and synchronized on-site measurements. Localization sets are candidates per section, without a probabilistic confidence level. For D10, preserve the trajectory-based segmentation and publish separately the measured series results if compatible series become available. The verdict applies to the offline synthetic benchmark.

Read the [reconstruction of losses and localizations](incidents-d05-pertes.md) on the 627 reserved segments.
