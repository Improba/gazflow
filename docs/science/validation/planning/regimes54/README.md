# GasLib-582: compare two programs when the regulator opens

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**The 581 dates of J2 coincide at 100 s within the switching windows. The ranking remains suspended with this engine.** The correction announced below has been implemented and replayed in [report55](../report55/README.md). The accumulated mass defect of the rise exceeds the 100 µg threshold. The table reprints raw logs, and the [independent check](controle.json) fully confirms this single rejection cause.

| Program | Accepted steps | Restarts | Accumulated Defect J2 | Integration |
|---|---:|---:|---:|---:|
| Maintenance | 581 | 2 | 89.22 µg | 174.16 s |
| Rise | 581 | 2 | 103.74 µg | 174.78 s |

The [log](mesures.json) preserves the fingerprints of the steps and the accumulations at both ends of J2. Individual durations were measured during a simultaneous replay of both programs in a container limited to two CPUs. These durations exclude window search and preparation.

## What the full check concludes

The independent reader re-reads J1, the two realizations, and the 48 h period. Dates, operating modes, service at 129 outlets, final inventory, and 48 h balances pass. No delivery discrepancy appears between the two programs. The J2 defect is recalculated from the pipes.

| J2 Defect, in µg | Maintenance | Rise | Threshold |
|---|---:|---:|---:|
| Grid at 100 s | 89.22 | **103.74** | 100 |
| Grid at 90 s | **106.73** | **113.67** | 100 |

The 90 s mesh therefore does not lift the rejection. The discrepancy arises from the pipes (104.83 µg increase at 100 s, versus −1.08 µg at nodes). Defects are positive for 377 steps out of 581 and do not cancel each other. The cumulative value represents 3 × 10⁻¹⁵ of the inventory, corresponding to about thirty rounding units in double precision. **The threshold is not modified and no program is classified.** A possible approach would be to shift a defect from one time step to the next in the continuity equation, then replay the entire campaign with this new scheme.

The first pass stopped after the first three hours of J2. The reference case of [replan50](../replan50/README.md) precedes the [compensated sum of exchanges](../bilan52/README.md), which modifies the three balance columns at each step. The reader now compares all other fields, which are identical between the two solvers over these 72 steps. The balance columns are recalculated separately.

## What changes upon returning to the setpoint

With the [peak shifted from 6 h to 9 h](../replan50/README.md), both day 2 schedules have 578 accepted steps and two restarts. The timestamps differ when `controlValve_6` returns to regulation. Daily demands match, but these logs do not establish that each outlet receives the same flow at every calculation time. The [compensated balance](../bilan52/README.md) did not resolve this rejection.

The [Rust module](../../../../../back/crates/gazflow-study/src/planning/regimes.rs) uses the initial observations of a new operating regime in **all** programs. It divides the day into fixed-duration windows and subdivides the windows where a regime shift has been observed, as well as the one immediately following each such shift. Each new date triggers a stop of the integrator at the original control command. The two trajectories are computed from the midnight archive. No hydraulic state interpolation is performed.

The additional window covers the solver restart. A first attempt at 100 s without this precaution yields **580 steps for steady state and 579 for the rise**. After 127,200 s since the start of J1, steady state advances by 100 s and the rise by 150 s. With the additional window, both programs pass through 127,300 s, 127,400 s, and 127,500 s. The mesh is rejected if the accepted times still diverge.

## What the back-calculation verifies

The [Python reader](verifier.py) builds the expected dates by scanning the day from the [previous record](../replan50/grille.json). It checks all commands added to their origin segments, then reuses controls C12 on the XML data, pressures, flows, station, and 278 pipes. At each time step, it compares the downstream available pressure after losses to the setpoint of `controlValve_6`. All other operating modes must remain unchanged. For the station, the residue normalization scale may vary between rounding units at midnight. Its positivity is separately controlled with respect to the mode, setpoint, and active equation.

The dates of J1, the midnight choices, and the first three hours of J2 must preserve their fingerprints. The two restart steps are counted within the attempted stages. The service remains controlled at 10⁻⁸ kg/s per customer and per time step, then at -than 10⁻⁶ kg per customer and per hour. Each mass balance over J1, J2, and 48 hours preserves its three controls at 10⁻⁷ kg. The final inventory must recover at least the initial level in both mass and PCS energy. Net inventory variations are compared against fuel consumption. The base price remains at 0.50 €/kg, with a surcharge between 3 and 9 hours. A mass balance failure suspends the ranking of the affected grid.

## Reproduce

The [quick tests](test_regimes.py) run without GasLib data. In the backend container, from `back/`, execute the following commands.

```sh
cargo test --locked --offline -p gazflow-study --lib planning
cargo test --locked --offline -p gazflow-study --test multi_period_planning --test planning_service
python3 -B -m unittest discover -s /app/docs/science/validation/planning/regimes54 -v
```

For long replay, restart [the construction of the benchmark and archives](../replan50/reproduction.md). Preserve the steady-state solution `/steady`, the reference `reference150` under `/archive` (logs J1, archives, plans, decision), and the GasLib inputs in `back/dat`. In a disposable copy of the repository, start from the file `replan50b.rs` generated in this procedure. From the root of the copy, create only the additional example.

```sh
set -eu
src=back/crates/gazflow-io/examples
p=docs/science/validation/planning/regimes54
test ! -e "$src/replan54.rs"
patch --batch --fuzz=0 -s -o - "$src/replan50b.rs" < "$p/replan54.patch" > "$src/replan54.rs"
```

In the backend container with two Rayon processes, from `back/`, create a new results directory under `/out`. The benchmark example imports the scheduling module via its path to avoid circular dependencies between libraries `gazflow-io` and `gazflow-study`.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
cargo build --offline --locked --release -p gazflow-io --example replan54
p=/app/docs/science/validation/planning/regimes54
for GRID in 100
do
  export GRID
  mkdir "/out/$GRID"
  target/release/examples/replan54 /steady actual_hold /archive/truth/actual.json > "/out/$GRID/actual_hold.jsonl" &
  maintien=$!
  target/release/examples/replan54 /steady actual_quarter /archive/truth/actual.json > "/out/$GRID/actual_quarter.jsonl"
  wait "$maintien"
  code=0
  python3 -B "$p/verifier.py" "/out/$GRID" /archive /steady dat "$GRID" > "/out/rapport$GRID.json" || code=$?
  test "$code" = 1
  test -s "/out/rapport$GRID.json"
  echo "Grille $GRID s, code du contrôle $code"
done
```

To reproduce only the exploratory rejection at 100 s, work in another disposable copy. From the root, before compiling the benchmark, apply [the variant without additional window](sans_garde.patch). Launch only the two calculations with `GRID=100`. Add `--pilot` to the verification command. The control must stop at the first delayed step, without classification.

```sh
f=back/crates/gazflow-study/src/planning/regimes.rs
patch --batch --fuzz=0 -s "$f" < docs/science/validation/planning/regimes54/sans_garde.patch
```

## Limits

Windows are known after an initial replay. This calculation compares already frozen decisions. It does not predict the physical instant of a switch. The module handles step-wise or ramped controls, without conditional events, left-side limits, or composition changes. It accepts up to 100,000 additional dates before merging with control commands. The solver retains responsibility for the inverse Courant floor, which is approximately 82 s here.

The test covers two scenarios: a synthetic demand and an active station. Sensors and prices are fictitious. It neither demonstrates the optimality of a schedule nor validates agreement with operational measurements or with SIMONE.
