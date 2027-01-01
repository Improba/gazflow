# Memory use of the five-run resolution check

[RefinementStudy::posterior_compact](../../../back/crates/gazflow-core/src/transient/adaptation/posterior.rs)
is an opt-in Rust interface to the [same five-run check](refinement68.md).
Use `posterior(policy)` when the individual trajectories are needed for
inspection. Use `posterior_compact(policy, max_values_per_run)` for the
comparison alone. Both return a `PosteriorReport`. A successful compact
replay retains its initial state and **only the final sample** in
`series.samples`, even when the study requests intermediate outputs.
`series.accepted_steps` counts all accepted steps. Rejected trials, solver
stops, event records, station switch intervals, model stamps, per-pipe
indicators and Courant floors follow the full interface.

## What is compared

The [observer](../../../back/crates/gazflow-core/src/transient/adaptation/posterior/history.rs)
runs at each accepted endpoint, before the previous detailed sample is
released. It records time, inventory, every node pressure, every element
inlet flow and every pipe outlet flow, all at the original floating-point
precision. It also keeps the integrator and mode-change flag at every step.
Adjacent identical active equations and stopped-station sets share one
snapshot after exact equality checks. Observation leaves the requested
hydraulic detail grid unchanged.

Both interfaces check the complete accepted partitions, including fine
endpoints inside a coarse interval. They compare the same pilot endpoints
and steady states with identical contraction, reversal and marking rules.
No interpolation or thinning takes place. A missing value terminates the
ordered observation at that point so later values cannot shift into its
position. An unresolved comparison remains unresolved. The compact report
cannot supply intermediate states for a separate balance audit.

## Budget

For `V` nodes, `E` elements including `P` pipes, and an accepted-step
limit `S = policy.max_steps_per_run`, require

```text
max_values_per_run >= S * (2 + V + E + P)
```

The check uses division to avoid product overflow. Insufficient capacity
returns `Stop::Invalid` before the first solve, even if a shorter realised
run might fit. The five independent attempts each retain the same cell
and accepted-step limits as the full interface. At most four packed
histories coexist. After the spatial comparison, the spatial pilot and
control histories are released before starting the temporal control.
The live scalar payload thus occupies at most `4 * 8 * max_values_per_run`
bytes. This counts stored values only. Step metadata, mode snapshots
(up to one per accepted step), allocator overhead, temporary storage,
solver workspaces, diagnostics and the returned report are additional.
The scalar budget cannot guarantee a process memory limit.

## Measurement protocol

The [regression and measurement fixture](../../../back/crates/gazflow-core/tests/transient_memory79.rs)
uses two synthetic binary trees with 8 and 16 leaves. Each pipe is
1 km long and 0.8 m in diameter. The horizontal, frictionless, isothermal
ideal gas starts at 320 K and 3 MPa. Alternating leaves follow linear
signed injections through 0, −1, 1, −0.5 and 0 kg/s at 16 s intervals or
the same sequence multiplied by −0.5. The starting mesh has eight cells
per pipe. Implicit Euler starts with a 1 s ceiling. Each run has limits
of 1,024 cells and 256 accepted steps. The compact limit is 23,808 values
per run. Thresholds remain 5 Pa, 0.001 kg/s and 0.001 kg.

On Linux, build once and run each case in a fresh process in the backend
container, from the Cargo workspace. Use the same binary for all measurements.

```sh
cargo test --locked --profile validation -p gazflow-core --test transient_memory79
for leaves in 8 16
do
  for history in full compact compact full
  do
    LEAVES="$leaves" HISTORY="$history" cargo test --locked --profile validation \
      -p gazflow-core --test transient_memory79 peak_memory -- --ignored --exact --nocapture
  done
done
```

Each test reads its own Linux `VmHWM` after the five attempts and before
removing any samples from the full report. This measures peak resident
memory including the test harness and excludes compilation. The fixture
then reduces the full histories to the last sample, checks sample and
comparison counts, and prints the SHA-256 digest of the resulting JSON for
comparison with the compact report. The regular tests compare the serialized
reports directly, including failures, unequal partitions, output requests and
an unresolved pressure event.

## Observations

On x86-64 Linux, Rust 1.88.0, validation profile, each comparison covered
128 spatial and 64 temporal pilot endpoints plus the respective steady
states. Both paths solved 704 accepted steps across the five replays.
The following peaks are in KiB, in execution order. The reduction uses
one minus the ratio of the two compact and two full arithmetic means.

| Pipes | Full | Compact | Compact | Full | Reduction |
|---:|---:|---:|---:|---:|---:|
| 14 | 39,872 | 9,736 | 9,796 | 39,912 | 75.5% |
| 30 | 67,520 | 12,400 | 12,460 | 67,732 | 81.6% |

All four normalised digests agreed within each case. The hashes identify
this build and these reports, including the version in the model stamp.

| Input | SHA-256 |
|---|---|
| Test executable | `5b71fb494add69792ddac8036d6754f7a881884582d612e30526066f81afb58c` |
| 14 pipes | `c2031ac03a39d291d04ca0b7f2b56263341976fdfe89c491a40e6eaaaf7fc2dc` |
| 30 pipes | `df1cc5669c3494b2402a57bff1971c1673e0e16328f51db8ffa835cb31fb7c7d` |

These are process measurements on two constructed hydraulic networks,
with two repetitions per method. They establish reduced memory use for
these tests. They provide no runtime guarantee, field validation, or
estimate of memory savings during composition or thermal transport.
