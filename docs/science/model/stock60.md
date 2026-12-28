# Drive a pressure ramp via external replays

On [GasLib-4197, nomination 1590](../validation/transient/c05/pilotage60/README.md), the [GazFlow-study pilot](pilotage59.md) sets the pressure of `source_11` to 24 h. The external simulator preserves initial guesses, parcel transport, and instruments from the [relaxation benchmark](../validation/transient/c05/fenetre59/README.md). The 23 h command and all other flow commands remain fixed. The [replay of work package 62](../validation/transient/c05/reprise62/README.md) reuses the reference case prefix for probes and proposals at 75 s. It retains the controller's transport and rejections. Confirmation and the 37.5 s day start from the steady state. The hydraulic experiment C12 preserves its own domain.

## Shared calculation with the multi-source pilot

The parameter $u$ in Pa denotes the difference between the final pressure and the source's reference pressure. Once the absolute reference pressure is known, the simulator linearly interpolates between the 23 h point and this final setpoint. The bounds of $u$ must already account for source limits. For this test, the range spans from the reference command to zero. This choice allows only an upward adjustment of the final pressure relative to the reference.

At horizon $T$, the simulator provides variation $M(T)-M(0)$. The [adapter](../../../back/crates/gazflow-study/src/planning/pilotage/external.rs) derives the deviation from target

$$ F(u) = [M(T)-M(0)] - [M_\star-M(0)]. $$

The target $M_\star$ equals $M(0)$ if `target_stock_kg` is omitted. Both pilots call the [same correction function](../../../back/crates/gazflow-study/src/planning/pilotage/correction.rs). It estimates sensitivity using two probes at 0.1% of the tuning range, or using one probe and the current state at a bound. Here, the first probe increases pressure by approximately 9.61841 Pa. The slope originates from the replays of this campaign. The [historical tuning at 300 s](../validation/transient/c05/stock58/README.md) used an initial estimate derived from prior tests.

With a single command and a usable slope $g$, the linear model projection reduces $u-F(u)/g$ to the admissible interval. A probe outside bounds blocks the corresponding direction. The pilot accepts an admissible correction if it strictly reduces the absolute value of the deviation. It may halve the displacement up to eight times and re-estimates the slope at each new iteration. A failure to converge does not prove physical impossibility of the requested storage.

## Replay contract

`Campaign::run` receives a simulation function that transforms a `Command` into a `Observation`. For a distributed calculation across multiple processes, `Campaign::advance` relists the history from the beginning and recalculates each decision without restarting the simulations. The [example stock60](../../../back/crates/gazflow-study/examples/stock60.rs) reads this campaign from the standard input. To initialize a campaign, in the backend container under `/app/back`, use the following file.

```json
{
  "initial_delta_pa": -9618.40996167123,
  "min_delta_pa": -9618.40996167123,
  "max_delta_pa": 0.0,
  "frozen_until_s": 82800,
  "horizon_s": 86400,
  "max_step_s": 75,
  "fine_step_s": 37.5,
  "stock_tolerance_kg": 0.05,
  "fine_tolerance_kg": 1,
  "balance_tolerance_kg": 1e-7,
  "max_iterations": 4,
  "history": []
}
```

```bash
cargo build --locked --profile validation -p gazflow-study --example stock60
target/validation/examples/stock60 < history.json
```

The `next` field indicates the step, the pressure difference in Pa, and the requested step ceiling. The [campaign script](../validation/transient/c05/pilotage60/regler.py) adds a daily observation integrated since the origin to `history`. The indices of `candidate` and completed iterations start at zero. An exit code of 0 covers either an additional calculation request or a successful verification. Only `verified: true` attests to the two meshes. A rejection yields code 1 with a reason. An inconsistent input or a read/write error yields code 2.

| Step | Passage condition |
|---|---|
| `baseline` | The reference case must end at the horizon with limits and balance conforming. |
| `probe` and `proposal` | Same initial state, same prefix up to and including freeze, and requested control. A limit or balance violation excludes the trial from correction. |
| `confirmation` | After an inventory deviation with absolute value strictly less than 0.05 kg, a new calculation at 75 s must reproduce the entire observation and the trajectory fingerprint. |
| `fine` | The same control at 37.5 s must preserve the origin, respect limits and balance, and yield an inventory deviation with absolute value strictly less than 1 kg. The maximum allowed steps after freeze must decrease. |

A tighter control threshold preserves a margin before verification at 1 kg. It does not guarantee success on the reserved mesh. This mesh never participates in the correction process. Its temporal observations differ from those at 75 s, which excludes a bit-by-bit comparison of prefixes between the two meshes. In case of rejection, the proposal remains identifiable in the report.

## Scope of the proof

The pilot checks the sequencing of tests, their indicators, and the consistency of fingerprints. The [trace reader](../validation/transient/c05/pilotage60/controle.py) must establish these indicators from raw days' data. It verifies inputs, geometry, model, mesh, imposed stops including freezing, setpoints, and observed limits. The field `limits_ok` reports the benchmark controls. The field `max_balance_error_kg` must cover the maximum absolute defect per step, accumulated engine and balance totals recalculated at each step from linepack and net cumulative flow. Its upper limit remains at 10⁻⁷ kg. Trajectory fingerprints exclude computation and memory time measurements. An isolated history does not allow verification of raw data nor independently confirms that a recalculation has been performed.

The [unit tests](../../../back/crates/gazflow-study/src/planning/pilotage/external/tests.rs) impose an analytical response with a slope of 2.5 kg/Pa, a zero at −923.75 Pa, and a 0.25 kg offset on the fine grid. They verify search, history restart, and rejection. The hydraulic campaign on GasLib constitutes a simulation comparison over two steps on a single scenario. Synchronized field measurements are missing to quantify the physical error in restitution.
