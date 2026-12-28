# GasLib-582 under load for twelve hours

This supplementary benchmark measures a **synthetic transient with prescribed
controls**. It retains all 582 nodes, 609 branches and 278 pipes of the
[D14 benchmark](../d14-full-networks/README.md). All five stations retain their original connections.
Can all five compress for twelve hours, at what computational cost and
with what differences between meshes?

The [`directed` variant](#replay-on-fe2a512-on-20-december-2026) integrates the twelve hours in a **median of
2.358 s** on two threads in the 20 December 2026 replay with `fe2a512`.
It meets the refinement checks, nodal limits and port checks described below.
There is substantial internal circulation through station 5. This reference
case measures the numerical work of a simulation under load. Drawing
conclusions about an operator’s consumption would require actual machine
maps, combined decisions and a verified nomination.

## Scope of comparison with the paper

[Section 4 of Domschke, Kolb and Lang](https://link.springer.com/article/10.1007/s00186-021-00765-7#Sec4)
describes a steady-state start, six variable outlets and five controlled
stations. Equation (22) combines energy and deviations from pressure targets
at outlets 9, 113, 116 and 122. The section provides curves but omits the
full nomination, CDF decision and numerical control and target series
needed for an identical replay.

The benchmark uses the same horizon, network, outlets and four probes.
The flow rates, pressure ratios, ramp shapes and valve positions below
are local assumptions. The paper controls adiabatic head. Here the solver
derives head and shaft power from the specified port pressure ratio.
The benchmark performs no optimization and computes neither pressure
penalties nor runtimes relative to the authors’ software. Their 20 s
and 250 m reference is finer than the grids used here. The benchmark
criteria leave existing validations unchanged.

## Verifiable assumptions

The [Rust program](../../../../../back/crates/gazflow-io/examples/temoin_582.rs)
reuses D14 loading, inventory and SI conversion. It verifies topology
and passes hashes of the local GasLib-582.net and GasLib-582.cs files to
the [reader](audit.py). Raw data stay local.

- Pure isothermal methane at 288.15 K. The D14 GERG-2008 table covers
  1 to 250 bar absolute with 121 points. Each test recomputes steady
  state on its own mesh. Parallel assembly and fixed-step TR-BDF2 run
  without local step-size adaptation. All accepted states are returned.
- Except for adjustments in `balanced` and `directed`, the 123 constant
  outlets each withdraw 0.4 kg/s. Source 1 injects 0.4 kg/s. Source 14
  sets pressure and supplies the remaining injection and linepack change.
  Other inlets have zero prescribed flow except for the two additional
  supplies in `directed`.
- The dimensionless level `x` follows 0, 1, −0.5, 0.75, −1, 0.5 and 0
  at two-hour intervals with linear interpolation. Variable withdrawals
  are `2 + a × x` in kg/s. Total demand ranges from 59.4 to 63 kg/s
  before adjustment of low-pressure outlets.

| Outlet | 5 | 9 | 21 | 113 | 116 | 122 |
|---|---:|---:|---:|---:|---:|---:|
| a (kg/s) | 0.60 | 0.50 | −0.30 | 0.40 | 0.35 | 0.25 |

Active variants before `directed` close valves 1, 7, 10, 11, 20 and 25 and
keep valve 9 open to supply outlet 21 and the suction side of station 4.
Valves 7, 10 and 11 prevent parallel return flows through that station.
The first three stations connect the same two pressure groups. A common
control and equal weights determine the split. Port ratios are
`1.05 + 0.004 × x` for 1 to 3, `1.04 − 0.002 × x` for 4 and
`1.01 + 0.001 × x` for 5.

The five equivalent machines use the generic model with an adiabatic
efficiency of 0.8. For an internal ratio between 1 and 1.5 the synthetic
envelope spans 0 to 500 kg/s with a cap of 30 MW per station. Declared
terminal losses are retained. The test excludes machine maps, drives,
fuel consumption and combined CDF decisions. A station that stops, has
zero flow or power, or violates its envelope invalidates the active case.

| Variant | Absolute pressure anchor | Settings |
|---|---:|---|
| `regulated` | 63 bar | Five stations and pressure reduction, initial estimate of downstream pressures |
| `split` | 63 bar | Same controls, separate initialization of laterals |
| `smooth` | 63 bar | Separate initialization and smoothed station controls |
| `balanced` | 63 bar | Same smoothed controls, reduced load at low-pressure outlets |
| `directed` | 63 bar | `balanced` with supply and valves reconfigured for published flow directions |
| `active` | 55 bar | Five stations with D14 regulators |
| `passive` | 55 bar | Diagnostic reference with D14 positions and no compression |

Synthetic D14 closes regulators 1 and 2 and bypasses the rest. Each 63 bar
variant also closes 8 and 11 and uses five [C07](../../nominations/c07/cold-3104-commands.json) setpoints.
Regulators 7, 9, 10, 13 and 15 target 38, 13, 3.6, 7 and 7.6 bar absolute,
respectively. In `regulated`, each setpoint also provides the initial
Newton estimate for its downstream lateral. The 63 bar anchor accounts
for the 61.91325 bar minimum at internal node 3. The `active` variant may
exceed limits on low-pressure laterals. The reader flags affected nodes.
Completing the integration establishes neither admissible pressures
nor an admissible nomination.

### Variants after the first test

The `split`, `smooth`, `balanced` and `directed` tests compute an additional
steady-state initial guess for the five pressure-reducing laterals.
Each regulator must separate a subtree without pressure anchors from
the upstream network. The load at its inlet is the algebraic sum of
withdrawals in this subtree, including sub-laterals. Regulators 7, 9,
10, 13 and 15 serve 95, 21, 18, 3 and 16 outlets respectively, some in
cascade. During initialization each regulator is closed. Its downstream
port receives the pressure setpoint and its upstream port supplies the
lateral load. The resulting state provides nodal and pipe pressures and
initial flows. The five regulators are then reconnected, the auxiliary
conditions removed and the full steady-state solve repeated before
starting the transient.

In `smooth`, `balanced` and `directed`, all six variable withdrawals remain
unchanged. For station ratios alone, the level `x` is replaced by
`(1 − cos(2πt / 43 200)) / 2` at multiples of 300 s with linear interpolation
in between, even for steps of 150 and 75 s. This control reduces abrupt
slope changes and covers a narrower range than in the first test. In
`balanced` and `directed`, each of the 18 outlets with an upper bound
below 4.2 bar withdraws 0.1 kg/s. Total demand then ranges from 54 to
57.6 kg/s. These exploratory cases were defined after observing failure
of the first test. They retain the thresholds and receive separate verdicts.

### Correcting flow directions

Independent branch checks prompted `directed`. It retains the withdrawals,
station controls, five pressure reductions and separate initialization of
`balanced`. Closed valves are now 1, 2, 7, 9, 20, 25 and 26. Valves 10 and
11 are open. Source 10 injects 12 kg/s to supply the suction side of
station 4 in the direction permitted by valve 10. Source 18 supplies
5 kg/s upstream of pipes 275, 273 and 278. Source 14 continues to balance
the main network. Regulator 6 is closed and return flow passes through 23.

Regulator 3 is also closed. Its downstream side serves only dead-end
pipe 7, between `innode_26` and `innode_25`, without withdrawal. The branch
remains discretized in a two-node island with a pressure of 10 bar at
`innode_26`, matching the C07 setpoint. The reader checks that anchor
flow for this island stays within 10⁻⁶ kg/s of zero. The input graph
still contains 582 nodes, 580 of them in the main component.

## Checks and decision

The [protocol](protocol.json) sets local thresholds. Timings cover only `simulate`,
after loading, table preparation, steady-state solution and initial-state
creation. JSON extraction is excluded. Initialization time is reported
separately. The `time_ok` decision requires at least three runs of the
same variant at 300 s and 2 km, with identical trajectories and the same
thread count. The exploratory budget requires a median strictly below
5 s, half the 24 h D14 budget. It does not predict performance over 24 h.

The reader checks timestamps from zero to 43 200 s, the six prescribed
flows to within 10⁻⁶ kg/s, the residual of the port pressure ratio
equation to within 1 Pa, operation of all five stations and the presence
and finiteness of all values. It requires a linepack change of at least
1 kg and a change of at least 1 Pa at one of the four probes. Net inflow
is positive in the balance. At each timestamp the reader compares the
change in linepack with cumulative net boundary mass using the engine’s
quadrature. It also checks the cumulative solver residual. Both absolute
maxima must stay below 10⁻³ kg and the maximum local continuity residual
below 10⁻⁶ kg/s.

Mechanical shaft energy per station is integrated by the trapezoidal rule
over all output times, including the initial state. Temporal checks
compare 300 with 150 s, 150 with 75 s and 300 with 75 s at 2 km.
The spatial check compares 2 km with 1 km at 150 s. Maxima at shared
timestamps cover all nodal pressures (1 000 Pa), all branch flows in
their stored orientation (0.25 kg/s) and absolute linepack (100 kg).
Energy differences are relative to the finest integrated energy for
each station and limited to 0.5%. These comparisons measure solution
sensitivity. They give no error bound against an exact solution.

`active_witness_ok` requires an active variant, acceptable runtime,
all refinements and numerical checks. `published_node_pressure_bounds_ok`
checks the topology’s nodal ranges separately at every timestamp.
A false result requires disclosing the violation in any physical
interpretation. With `--net`, the [XML checker](xml_limits.py) independently reads
the input bounds after checking the file hash. It compares all 609
signed branch flows in the file orientation and, for recent records,
all 160 net terminal flows. Normal flows in thousands of m³/h are
converted using normal methane density from the D14 loader
(0.7174442220849302 kg/m³ measured on `directed`). Pipe pressure bounds
are checked at both ports. Station and regulator bounds are checked at
the inlet and outlet where declared. Differential pressure is checked
in absolute value. Flow and pressure residuals use the same thresholds
of 10⁻⁶ kg/s and 1 Pa. This additional check postdates the first test.
It assesses neither distinct outlet flows for pipes with storage nor
pressure extrema inside cells. It validates no delivery contract.
The `all_checks_ok` verdict also requires these XML checks to pass.
Net terminal flows are absent from the first two recorded series, so
their check is `null`. The passive variant can never validate the active
reference case.

## Measurements

In release mode with two Rayon threads, `regulated` stopped before the
first step. Steady-state initialization failed to converge after Newton
stagnated and pseudo-transient continuation exhausted its iterations.
This observation does not establish that the settings are infeasible.

In the [55 bar active run](active.json), the median time of 2.302 s meets the
budget. All five stations compressed throughout the 144 steps of 300 s.
Shaft energy reached 3 155.89 kWh and the linepack range reached 16.18 t.
The maximum mass residual was 1.24 × 10⁻⁷ kg. The four probes remained
within their ranges. **60 other nodes exceeded their limits**, including
outlet 58 by 49.88 bar. At shared timestamps for the 300 and 75 s steps,
maxima reached 464 Pa, 1.180 kg/s and 116.46 kg, with a maximum relative
energy difference of 0.0554%. Flow and linepack exceeded the thresholds.
The spatial check passed. The first test therefore remains rejected.

During initialization of `smooth`, Newton stopped after 55 iterations.
The dominant normalized residual of 0.01375 concerns momentum in
`pipe_82[2]` downstream of regulator 10. Demand on this lateral drops
from 7.2 to 1.8 kg/s in `balanced`.

The [`balanced` run](balanced.json) achieved a median of 2.408 s with all five stations
active and all 582 nodes within their ranges. Mechanical energy was
3 583.39 kWh. Sensitivity to refinement met the specified thresholds.
However, the additional branch check found five reversed flows on pipes
273, 275 and 278, valve 9 and regulator 6. Bypassed regulator 3 also
exceeded its downstream pressure bound by 20.12 bar. These results
explain why this case alone cannot establish network admissibility.

### Historical record with flow direction checks

The [historical `directed` record](directed.json), available before the replay on
20 December 2026, covers the optimized gas table and viscosity version
in release mode with two Rayon threads and a two-processor quota. The
three runs at 300 s and 2 km took 2.613 s, 2.983 s and 2.741 s.
Exported trajectories are identical. Integration over 896 cells took
144 steps and 288 implicit stages without rejection. All 582 nodal
pressures stayed between 2.284 and 66.490 bar absolute and within
individual network bounds. The 609 branch checks and 160 boundary
flow checks detected no violations, including in the four comparisons.

| Comparison | Maximum pressure difference (Pa) | Maximum flow difference (kg/s) | Maximum linepack difference (kg) | Maximum energy difference per station (%) |
|---|---:|---:|---:|---:|
| 300 and 150 s | 9.323 | 0.004509 | 1.677 | 0.000535 |
| 150 and 75 s | 10.033 | 0.005909 | 0.463 | 0.000166 |
| 300 and 75 s | 3.561 | 0.004528 | 2.054 | 0.000701 |
| 2 km and 1 km at 150 s | 0.010 | 0.000025 | 0.204 | 0.000000323 |

The 1 km refinement contains 1 605 cells. Some differences decrease
nonmonotonically, precluding inference of a convergence order.
The maximum mass residual over all six runs remains below
8.63 × 10⁻⁸ kg. At 300 s the linepack range is 11.973 t and the net
increase over twelve hours is 52.681 kg. Source 14 injects between
36.162 and 40.567 kg/s. Absolute flow at the second anchor remains
below 10⁻¹⁵ kg/s.

Cumulative shaft energy is **3 555.41 kWh**. Station 5 accounts for
2 467.22 kWh and compresses 101.55 to 106.46 kg/s, more than the total
withdrawal. Network loops allow this internal circulation. The imposed
configuration establishes neither energy efficiency nor feasibility
with the machine catalog.

### Replay on `fe2a512` on 20 December 2026

| Step and mesh | Simulation 1 (s) | Simulation 2 (s) | Simulation 3 (s) | Median (s) |
|---|---:|---:|---:|---:|
| 300 s, 2 km | 2.322 | 2.358 | 2.437 | 2.358 |

The three runs with two Rayon threads form a series unpaired with
the historical record. Each nominal run reaches 43 200 s in 144 steps
and 288 implicit stages without rejection, with 896 cells. All six runs
in the campaign reproduce the historical trajectories and refinements.
Numerical checks, nodal pressure ranges and checks on all 609 branches
and 160 terminals pass. The exploratory 5 s budget is met for the
reference mesh and time step.
[Condensed record and measurement checks](../d14-full-networks/README.md#direct-comparison-on-gaslib-135-20-december-2026)

## Replay

Prepare unversioned data following D14 instructions. From the backend
container’s `back` directory, run the tests and build within the allocated
CPU quota. Adjust only the binary path if the container uses a different
build directory.

```sh
cargo test --release --locked -p gazflow-io --example temoin_582
cargo build --release --locked -p gazflow-io --example temoin_582
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1
exe="${CARGO_TARGET_DIR:-target}/release/examples/temoin_582"
mode=directed
net="$PWD/dat/GasLib-582.net"
out="$(mktemp -d)"
"$exe" 300 "$mode" >"$out/300a.json"
"$exe" 150 "$mode" >"$out/150.json"
"$exe" 75 "$mode" >"$out/75.json"
"$exe" 150 "$mode" 1000 >"$out/150fine.json"
"$exe" 300 "$mode" >"$out/300b.json"
"$exe" 300 "$mode" >"$out/300c.json"
cd ../docs/science/validation/benchmarks/temoin-582
python3 -B -m unittest -v test_audit
python3 -B audit.py --net "$net" "$out"/*.json
```

Keep stderr for any interrupted run. Without complete output, discard the
empty file and process each other variant in a separate directory.
One complete file suffices for diagnostics. With an incomplete series the
corresponding decision is `null`. The analyzer returns zero only when
the active case passes numerical and timing checks, nodal ranges, branch
checks and terminal checks.
