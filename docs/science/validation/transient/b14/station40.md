# GasLib-40, local control of station 4 on B14 days

**Decision.** The three published suction pressure ranges are compatible with group 4 at 7,000 rpm. At the six synchronous extrema, the absolute differences between local prediction and benchmark remain below 2.535 × 10⁻⁶ Pa at discharge and 1.21 × 10⁻¹³ kg/s for each of the two flow rates. The B14 tolerances of 1 Pa and 10⁻⁶ kg/s are applied. No adjustment uses discharge or the Rust calculation fuel.

| Variant | Suction extrema times (s) | Tree reserve (kW) ≥ | Pumping (kJ/kg) ≥ | Choking (kJ/kg) ≥ | Discharge (bar abs) ≤ |
|---|---|---:|---:|---:|---:|
| Nominal | 34,500 and 78,900 | 1 492.04 | 32.81 | 9.25 | 60.05 |
| Peak | 34,800 and 81,300 | 1 491.63 | 32.82 | 9.21 | 60.04 |
| Unavailability | 38,700 and 84,300 | 1 529.38 | 36.83 | 7.75 | 56.62 |

The conservative bounds cover the entire range between the observed pressures of each variant, for the declared local model. Predicted outputs are compared against the journal at the **six instants** when extrema coincide. The delivered flow and fuel are linked by mass conservation, and thus do not constitute two independent validations.

## Method and limits

The script directly reads the three public GasLib-40 XML files after integrity fingerprint checking. The only branch from `source_3` goes to `innode_4`, fuel is drawn from the source, and port losses are zero. The group contains a single machine. The assumptions specific to B14 are 40% of the nominal value, 0.785 kg/m³ at normal conditions, ideal gas at 288.15 K, κ = 1.3, air at 15 °C, and a PCI of 50 MJ/kg. The network and three time horizons fingerprints are imposed. Logs alone do not confirm the closure temperature; this must be verified in the benchmark generator.

For suction pressure p from the log and fixed injection M = 63.236111… kg/s, the compressor volumetric flow is Q = (M − f) RT/p, with fuel flow f in kg/s. The polynomials in the .cs file give the specific head H in kJ/kg, the efficiency η and the chemical power b in kW. Bisection solves f = b((M − f) H/η)/50 000 in [0, b(Pmax)/50 000]. The predicted pressure is p·(1 + 1 000 H·(3/13)/(RT))^(13/3). The code makes no network solver calls.

For all pressures within each range, the extreme values of Q are directly derived from the rectangle in p and f. Over this interval, the quadratics are bounded at the endpoints and at the peak if it lies within the interval. This bounds the height, efficiency, both margins, and power by M·max(H)/min(η). This power remains below the turbine limit. The increasing consumption law thus feeds the fuel segment into itself. The absolute derivative of the application is bounded by 0.00254 over the three ranges, ensuring the uniqueness of the fixed point. Computation is performed in double precision, without certified arithmetic.

**Scope.** This is an independent local implementation control, conditioned by a pressure output from GazFlow and by the same public maps. It does not validate this pressure, the 288 individual steps, the linepack, or the network dynamics. The TRR154 references from B05 replace six stations with equipressure junctions, fix three pressures, and use another loading scenario. The steady-state GasModels comparison also employs derivatives. None of these cases provides an external reference for the active day. To verify each step locally, publish on the same timestamp the aspiration, discharge, real velocity, fuel, delivered flow rate, and operating mode. An external validation requires measurements or an independent second trajectory with the same control signals and active group.

The conventions follow the documentation in repositories `docs/science/model/04-stations.md`, `turbo-gaslib.md`, and `04a-drives.md`. Local data come from the corpus [GasLib](https://gaslib.zib.de/data.html), Pfetsch et al. (2012), *Validation of Nominations in Gas Network Optimization*, ZIB Report 12-41. The source files are not redistributed.

## Reproduction

Preserve the two logs from the [active day protocol](journee.md) after correction of the [initial diagnosis](equilibre-initial.md). Starting from the root, with the common [CPU budget](../../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization), the variables `PREMIER_PASSAGE` and `REJEU` designate these original campaign logs. Choose a private temporary directory for the results.

```sh
D=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$D" -p test_reference40.py
python3 -B "$D/reference40.py" "$PREMIER_PASSAGE" back/dat > "$RESULTATS/controle-1.json"
python3 -B "$D/reference40.py" "$REJEU" back/dat > "$RESULTATS/controle-2.json"
cmp "$RESULTATS/controle-1.json" "$RESULTATS/controle-2.json"
```

On December 17, 2026, six tests passed. The two outputs are identical. Their SHA-256 is `fa1547c04b78a3f2e44e6bbbccb274bc4577b6b88e63a93a04082451a6dd98fd`. This fingerprint relates to the format and order of the data in these two runs. The physical verdict is based on previous differences and bounds.

## Also verify the published steps.

By preserving the ZIP files and exports from the [F1 navigator route](../../../../testing/temps-etude-f1.md), the [step reader](f1_station40.py) can check the station values at each of the 288 published instants per day. This verification covers the original three GasLib-40 profiles. The same verification is possible on the second campaign if the setpoints remain identical.

```sh
python3 -B "$D/f1_station40.py" rapport-f1.json "$NAVIGATEUR" "$GAZFLOW_B14_ARCHIVES" back/dat
```

The control requires the report of the nine pathways and the six result and input pieces associated with the three calculations on the 40-node network. The fingerprints of the log, exports, and commands prohibit substitutions between variants. The internal boundary fingerprint published by the engine is checked for format and uniqueness. The reader does not recalculate it. It verifies the mode, speed setpoint, fuel, pressures, and flow rates at the station at accepted time instances, then retains the worst deviations and the first failure. Speed uses a relative threshold of 10⁻⁸ on a scale of 11 600 rpm. Pressure and flow thresholds remain those of B14.

The output code 2 indicates an incomplete or inconsistent proof, 1 a physical discrepancy, and 0 a local agreement at station 4 and at the outlet flows at 864 time instants. This last conclusion remains conditional on the published suction pressure. The overall acceptance verdict F1 and the verdicts for the other networks remain distinct.

### Check the withdrawals

The [service control](service40.py) reconstructs at each time step the flow rate of each of the 29 outlets. It sums the flows at the ends discharging into the node, subtracts those from facilities departing from it, and accounts for external fuel withdrawals. The upstream and downstream flow rates of a pipe may differ. A missing value renders the proof incomplete. The ZIP schedule, export time steps, and interpolated setpoint times must correspond. The absolute deviation from the setpoint must remain less than or equal to 10⁻⁶ kg/s.

During the [first pass F1](../../../../testing/temps-etude-f1.md), the reader retrieves the prescribed flows at the 25,056 outlet–time pairs. The largest absolute deviation is 3.91 × 10⁻¹⁴ kg/s, on `sink_25` at 300 s during unavailability. The 864 steps of station 4 satisfy the criteria. The maximum deviation at the refoulement reaches 2.59 × 10⁻⁶ Pa after ceiling. These checks pertain to published time instances. They neither measure the actual cumulative delivery between steps nor the service delivered on the ground.
