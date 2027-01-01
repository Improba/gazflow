# Sharing bound cells between transient stages

## Scope and implementation

The [local protocol](../../../../../plans/consolidation-76-81.md) compares
two release builds of the [D14 benchmark](../README.md) on the same host.
The reference is `050e4db3`. The existing sample profile identified network
preparation as one cost. A separate local instrumented run confirmed that
Newton assembly takes more time than preparation. The changes here address
repeated copying in both paths.

* On a hit of the existing [layout key](../../../../../../back/crates/gazflow-core/src/assembly/system/layout.rs),
  a system consisting of retained pipe and resistance cells can share
  the immutable bound cells, including equation slots. The cache belongs
  to one stepper on an immutable network. An active cell or station
  requires fresh device binding for the stage. An external bypass does
  not become part of the shared law.
* Group pressures and injections are read anew, even on a hit. Interior
  identifiers share their text. Do not construct equation labels if the
  previous labels will be reused. The [tests](../../../../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
  check new boundary pressures on a shared layout, a changed mesh,
  cold versus warm assembly and work buffer invalidation.
* The assembly borrows [each cell's forcing and storage laws](../../../../../../back/crates/gazflow-core/src/transient/pipe.rs)
  from the immutable stage array, including thermal expansion data.
  No Jacobian, iterate, friction factor or gas property is approximated.

## Results on a simulated day

The [eight pairs per law](results.json) include every measured simulation
after one warm-up pair. The ratios divide candidate time by reference
time within each pair. The difference of the two medians is a separate
statistic.

| Storage | Median before (s) | Median after (s) | Change in median | Paired ratio min / median / max | Faster pairs |
|---|---:|---:|---:|---:|---:|
| Isothermal | 9.062 | 8.158 | −10.0% | 0.818 / 0.930 / 1.041 | 6/8 |
| Thermal relaxation | 14.354 | 12.324 | −14.1% | 0.756 / 0.931 / 1.066 | 6/8 |

Both medians meet the 20% regression criterion. **Both miss the 2 s
objective.** Individual pairs include slowdowns. The paired median time
falls by about 7% for either storage law on this host. These observations
cannot establish a general speedup or a comparison with another simulator.

Both builds, including the instrumented ones, agree on the complete
serialized series for each law, the terminal state, physical balances,
factorizations and step counts. Each day has 288 accepted steps, zero
rejections, 580 implicit stages and 3,533 cells. The signed final balance
defects are +6.98 × 10⁻⁶ kg and −1.07 × 10⁻⁷ kg respectively. Agreement
between builds does not establish accuracy against measured pressures.

## Measurement conditions

The candidate core is `a1f828dc`. Both variants used Rust 1.88.0, the
repository release profile, Linux x86-64 on a shared Core Ultra 7 155H,
one worker and affinity to CPU 16 (an efficiency core). No other GazFlow
calculation ran during the recorded measurements. This is a within-host
comparison. Do not compare absolute times with native two-worker trials
on different cores or attribute the combined difference to a single edit.
All 29 stations are in bypass. These data say little about active controls.

The [instrumented pair](phases.json) used one extra run per build and law.
Preparation over 580 stages fell from 588 to 278 ms for isothermal storage
and from 496 to 237 ms for relaxation. Assembly remained much larger,
5.61 versus 5.03 s and 5.88 versus 6.00 s respectively. Scopes overlap.
One instrumented run does not estimate the dispersion of a phase cost.

## Repeat locally

Use Linux, Python 3.11+, Rust 1.88 and IPOPT in the backend Docker
environment. Mount the same unversioned GasLib corpus at `back/dat` for
both builds. In each checkout, from `back/`, run the following command.
Save the reported benchmark executable under a distinct path. Repeat
with `--features nlp-ipopt,d14-timings` for phase measurements only.

```sh
cargo build --locked --release -p gazflow-io --bench d14_full_networks \
  --features nlp-ipopt --message-format=json
```

From the candidate's repository root in Docker, use four saved executables
and fresh paths for the logs. On the recorded host, each Python command
that launched a solver was prefixed with `taskset -c 16`. Choose a CPU
available to your container when repeating the experiment.

```sh
d=docs/science/validation/benchmarks/d14-full-networks/consolidation81
python3 -B "$d/paired.py" /tmp/profile.jsonl --profile --run /tmp/base-prof /tmp/head-prof
python3 -B "$d/paired.py" /tmp/timing.jsonl --run /tmp/base-bench /tmp/head-bench
python3 -B -m unittest discover -s "$d"
```

Omit `--run` and the executable paths to reanalyse a log. The script
validates each run, including warm-ups, before reporting times. An
individual benchmark exit of 1 is acceptable only for a completed
over-budget simulation, which remains an explicit miss. Regressions
over 20% in median time fail the paired check. The archived summary
retains measured durations, build hashes, input identity, trajectory
digests, physical balances and counters. The offline tests reconstruct
the timing summary and reject corrupted comparison data.
