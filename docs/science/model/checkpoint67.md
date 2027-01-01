# Reusing a common transient history

[Work package 67](../../plans/qualification-67-74.md) compares in-memory
restarts with fresh integrations. The optional Cargo feature `c12-prefix`
keeps the [C12 planning interface](../validation/planning/c12-prefix.md)
and [linepack experiment](../validation/transient/c05/reprise62/README.md)
available. Their published measurements describe earlier implementations.
No server retains this history between requests.

## Which interval changes first?

The [interval comparison](../../../back/crates/gazflow-core/src/transient/prefix.rs)
uses existing hydraulic knots. It compares times, the command immediately
after the start, the interpolation rule and the command immediately before
the end. It also checks the initial left limit. This covers all hydraulic
controls, including the operating status of devices.

For a withdrawal revised at 120 s after a knot at 60 s, the safe cut is
60 s for a linear ramp and 120 s for a held change. A supplied left limit
allows a ramp and a jump at the same time. A change to that limit can
invalidate the ramp. Moving its endpoint also changes the slope. A new
or missing breakpoint ends the comparison even if the instantaneous
values agree, because calendar stops affect the step sequence.

`common_cut_s` returns the last common knot strictly inside the horizon.
It never inserts a stop. The solver checks that each actual candidate
matches the baseline through the selected cut, including candidates
omitted from the original list. The identity binds the effective network,
opening state, ordered intervals, cut, horizon, solver and model options,
gas specification, hydraulic parameters, mesh controls, output grid,
step windows, initial proposal and exit metering. Supplying the same
boundary digest on two different runs cannot establish compatibility.

## Observer contracts

* [StockPrefix](../../../back/crates/gazflow-core/src/transient/step_control/stock.rs)
  borrows a fixed network, configuration and initial state. `for_family`
  selects the common cut. `at_cut` takes the horizon and requested knot
  in seconds. The legacy `new` uses a 24 h horizon and the last interior
  knot. One snapshot retains the last accepted sample, including parcel
  state when enabled, the previous step, next proposal, work counters,
  diagnostics and linear cache. Only successful runs publish a snapshot.
  The observer receives the recomputed suffix. Prepend the first
  `reused_steps` observations from the saved baseline. An incompatible
  run starts from zero and leaves the original baseline available.
* [Planning families](../../../back/crates/gazflow-study/src/planning/prefix.rs)
  bind the template, locked periods, inventory constraints, sources,
  budget and verification limits. The cut ends the last locked period.
  The kernel verifies the equilibrium diagnosis and the sealed history,
  including exit mass quadratures. Replaying all accepted samples in order
  rebuilds observer balances and extrema. This path requires sequential
  direct ideal-gas hydraulics, detailed outputs and a prefix free of
  retries, restarts and mode changes. It rejects incompatible candidates.
  The serialized sample array has a default limit of 32 MiB per history.
  `with_history_limit` can lower it. This count excludes hidden quadratures,
  solver factors, observers and allocation overhead. It is not a bound on
  total memory. A cancelled integration cannot seed a later replay.
* [Linepack optimization](../../../back/crates/gazflow-study/src/planning/pilotage/correction.rs)
  uses the request's frozen instant. The first eligible probe builds the
  audited history. Failed eligibility or history checks disable reuse and
  cause a fresh calculation. The opening reference and final confirmation
  always run from the origin.

Both paths require imposed steps and output-only retention. Adaptive
control, conditional events, scheduled composition or temperature,
thermal parcel transport, table evaluation and post-jump step caps
disable reuse. Adaptive control and post-jump caps can look ahead across
a knot. Pending smoothing or station recovery also prevents capture.
The hydraulic thermal relaxation storage law is distinct from thermal
parcel transport. No snapshot or numerical factors are read from disk.
The total trajectory stage count includes the prefix. Only
`solved_stages` subtracts reused work.

## Reproduction and evidence

Run in the backend Docker container from the Cargo workspace.

```bash
cargo test --locked -p gazflow-core --lib --features c12-prefix transient::step_control::stock
cargo test --locked -p gazflow-study --features c12-prefix --test multi_period_planning --test pilotage
```

These synthetic tests compare numerical executions of the same solver.
They provide no pressure measurements, field validation or timing claim.

| Case | Check |
|---|---|
| One pipe with methane transport, 240 s | A linear change reuses four 15 s steps. A held change reuses ten 12 s steps. Compare every serialized sample and exit mass, stage counts, rejected steps and reductions with the fresh run. Earlier pressure changes and different step limits force a complete calculation. |
| One pipe over a day | Change the last pressure target on hourly ramps. At a 75 s ceiling the legacy day constructor reuses 1,104 steps and reproduces every serialized sample and exit mass. |
| One pipe with implicit Euler | Compare the exact serialized history budget with one byte less. Cancel during observer replay and check that another replay fails. |
| Two supply pipes, 195 s | A 75 s frozen period with a 12 s ceiling uses seven steps. Compare the selected trial with a fresh calculation. |
| Three periods with a valve outage | Lock two periods and use a 5 s ceiling. Replay 24 steps and compare the entire planning report byte for byte. A change to the second locked tariff is refused. |
| Stock correction, 180 s | Check both 10 s and 5 s ceilings. Request a 50 s cut with no hydraulic knot there. The optimization must fall back and retain the independent confirmation. |
