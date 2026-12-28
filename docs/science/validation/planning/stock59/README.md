# Automatically restore the initial inventory at the horizon

The local control `gazflow-back stock` manages several ramps at network entries, replays the proposal from the beginning, then verifies it with a finer time step **without changing the setpoints**. The default target is the initial gas mass in the pipes. To impose a different final inventory, specify `request.target_stock_kg` in kg. The [control model](../../../model/pilotage59.md) describes the correction and hydraulic controls.

## Usage

In the backend container, under the [CPU budget](../../../../testing/cpu-budget.md) of the campaign, from `/app/back`:

```bash
cargo build --locked --profile validation -p gazflow-server --bin gazflow-back
d=/app/docs/science/validation/planning/stock59
b=target/validation/gazflow-back
"$b" stock "$d/case.json" > /tmp/stock.json
```

The command also accepts `"$b" stock - < "$d/case.json"`. The [autonomous file](case.json) contains the network, the transient study `template`, the tuning request `request`, and the time step upper bound for verification `verification_max_seconds`. The limit is 64 Mio per input. The calculation takes place from the catalog and the server database. The protected mode prohibits this command.

* In `template`, set the horizon `duration_s`, the model, the mesh, the initial conditions, and the profiles. In `network`, specify the physical bounds of pressure and flow rate. Use keys `min` and `max`. The command rejects a numerical constraint that the network would otherwise ignore, for example `mass_flow_bounds_kg_s: {"maximum":1.1}`. A withdrawal profile carries a negative sign.
* In `request.controls`, designate from 1 to 64 existing linear ramp points at the inputs, either in absolute pressure (`pressure_pa_abs`, Pa) or in injected mass flow rate (`mass_injection_kg_s`, kg/s). Each point must be preceded by a point at `frozen_until_s` or later. For the freezing event to correspond to an accepted instant, include its date in the profiles or in `output_times_s`. The range `min` to `max` bounds the setpoint. Increasing `weight` penalizes the deviation relative to this range. Set `max_iterations` between 1 and 64. Sensitivity tests and rejections are added to the iterations.
* Set `stock_tolerance_kg` above 0 and up to and including 1 kg. The absolute deviation from the horizon must remain **strictly less** than this value. The balance error must satisfy `balance_tolerance_kg`, positive and at most equal to 10⁻⁷ kg. These two criteria are distinct. For the affected stations, `station_limits` associates with each identifier a mechanical power ceiling `maximum_power_w` and optionally `maximum_fuel_kg_s`.
* Choose `verification_max_seconds` below the tuning ceiling and at least equal to the solver floor. The verification preserves the effective mesh, the model, and imposed stops. It requires identity of setpoints, initial inventory, and target. The maximum number of **effectively accepted steps** must decrease over the entire horizon (`max_step_s`) and on the controlled portion after freezing (`max_step_after_freeze_s`). Output dates and adaptive control may limit effective refinement.

In the tests, `stock_change_kg` provides the variation since the start and `stock_error_kg` gives the signed deviation from the target. A desired increase in inventory can thus be achieved with a deviation from the target close to zero.

Code 0 and `accepted: true` indicate successful convergence of both meshes. The program to be reused is then `planning.program`. Code 3 indicates a rejection report. `planning.verified` designates only the replay of control settings in `planning.trials`, even if the finer verification fails. `verification` and `reason` must be examined prior to any use. A rejection does not prove impossibility of restoration. Input errors (code 2) and internal or availability errors (code 1) are reported on stderr. The fingerprint `input_sha256` covers the received bytes.

## Re-evaluate a forecast

Start from the accepted program, keep a copy in `previous_program`, and modify only future withdrawals in `template`. This example increases the final demand from 3 to 3.5 kg/s while keeping the first minute unchanged.

```bash
python3 - "$d/case.json" /tmp/stock.json > /tmp/revision.json <<'PY'
import copy, json, sys
with open(sys.argv[1]) as source, open(sys.argv[2]) as output:
    case, result = json.load(source), json.load(output)
if not result["accepted"]:
    raise SystemExit("Programme initial refusé")
case["previous_program"] = result["planning"]["program"]
case["template"] = copy.deepcopy(case["previous_program"])
rates = case["template"]["boundary_profiles"]["mass_injection_kg_s"]
rates["C"]["points"][-1]["value"] = -3.5
json.dump(case, sys.stdout, sort_keys=True, separators=(",", ":"))
PY
"$b" stock /tmp/revision.json > /tmp/stock-revise.json
```

On this two-pipe network, each trial starts from the initial state. The fingerprints of the historical records are compared against a constant mesh. The [recovery experimental device](../../../model/pilotage59.md) requires three connections and does not apply to the provided file. Program confirmation and fine-mesh checks always start from origin.

## Independent validations and limits

The predefined network consists of two horizontal pipes of 1 km and 0.5 m in diameter, one cell per pipe, and a common suction. The perfect gas at rest at 5 MPa and 300 K yields an analytical initial inventory of `2 × π × 0,25² × 1 000 × 5 000 000 / (500 × 300)` kg. A fixed step of 10 s is used for tuning, and a step of 5 s is used only for control.

For the first 60 s, both inputs increase from 0 to 1 kg/s and demand increases from 0 to 2 kg/s. Over the remaining 120 s, the integrated net mass amounts to `60 q` kg, where `q` is the final net flow rate in kg/s. For equal time intervals and weights 1 and 3, the solution with minimal correction distributes the error in the ratio 3:1. The two expected TR-BDF2 benchmarks are fixed prior to the trial.

| Case | Defect before correction (kg) | Final value (kg/s) | Final value B (kg/s) | Expected decision |
|---|---:|---:|---:|---|
| Final demand of 3 kg/s | −60 | 1.75 | 1.25 | Accept |
| Revision to 3.5 kg/s from the previous proposal | ≈ −30 | 2.125 | 1.375 | Accept |

A [usage test](../../../../../back/crates/gazflow-server/tests/stock_cli.rs) also requests an increase of 12 kg over the initial linepack, to within 1 g. Inlet A is capped at 1.5 kg/s and weight B increases to 12 to maintain the ratio of 3 to 1 before saturation. The balance then requires 1.7 kg/s at B. Another test caps both inlets at 1.1 kg/s, providing insufficient capacity to reach the original target.

Two counter-tests evaluate rejection on the second mesh.

1. With time step limits of 20 s and then 10 s, and outputs every 10 s after freezing at 60 s, only the past is refined. The global maximum decreases, but the future maximum remains at 10 s. The test requires code 3 even though the inventory is compliant on both meshes.
2. The next reference case restarts the initial study with implicit Euler and requests 2.5 kg/s at 60 s. The rectangles on the right show an inventory variation of `−45 + 65 q` kg at 10 s and of `−45 + 62,5 q` kg at 5 s. An exact correction at 10 s yields `q = 45/65`. It leaves **−45/26 kg** on the reserved mesh. The control must reject this program despite a numerically compliant balance and a correct restitution at 10 s.

## Results as of December 27, 2026

All eight command tests pass. The [report of the three simulations](resultats.json) provides data and compiled binary fingerprints with profile `validation`. Each setting includes seven trials, including confirmation at 10 s. A check at 5 s and, in replanning, the replay of the previous program are added to these trials. The initial inventory is 13,089.969390 kg.

| Case | Final flow rates at A and B (kg/s) | Deviation at 10 s (kg) | Deviation at 5 s (kg) | Verdict |
|---|---|---:|---:|---|
| Final demand of 3 kg/s | 1.75 and 1.25 | −7.11 × 10⁻¹⁰ | −7.22 × 10⁻¹⁰ | Accepted |
| Revised demand of 3.5 kg/s | 2.125 and 1.375 | +2.49 × 10⁻¹⁰ | +2.51 × 10⁻¹⁰ | Accepted |
| Euler counter-test | 2.269231 and 1.423077 | +1.29 × 10⁻¹⁰ | −1.730769 | Rejected |

For each mesh, the fingerprints of the first 60 seconds before and after revision coincide. On the six rejections in the table, the maximum balance error remains below 3.35 × 10⁻¹⁰ kg. The smallest observed pressure margin is 489,436 Pa, rounded down. The flow rate margin is zero at the start since both sources are at their lower bounds.

### Reproduce the measurements

With the variables `d` and `b` defined above, run the tests and produce a new report.

```bash
cargo test --locked --profile validation -p gazflow-server --test stock_cli
python3 -B "$d/verify.py" "$b" > /tmp/stock59.json
```

The [validator](verify.py) recomputes the expected balances, checks the setpoints within 0.0002 kg/s accuracy, the past freeze, margins, step count, fingerprints, and veto on the reserved mesh. It records the SHA-256 of the binary and input files. The analytical check focuses on inventory and flow distribution. The second mesh uses the same solver and equations. This bench does not measure pressures on an instrumented network, source availability, or spatial accuracy. The [GasLib-4197 calibration](../../transient/c05/stock58/README.md) remains a separate campaign. The [two-mesh control of 1590](../../transient/c05/pilotage60/README.md) employs the same correction as this pilot, together with an external simulation adapter for the initial conditions and bench instruments.
