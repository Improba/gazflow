# R08 · GasLib-4197 with derived commands and limits

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The study applies the public designation `hot_2476` to the **4 197 nodes, 4 466 links and 4 292 cells** of GasLib-4197. It measures deviations relative to the CDF and published technical values across the entire network. 28 serves `sink_178`. 110 and 100 feed sequentially the four outlets of sector 110, behind the closed valves 413, 421 and 422. [GasLib-4197 v1](https://gaslib.zib.de/data.html)

## Strict data reading

In strict reading, the CDF selection imposes an internal diversion for nodes 28 and 110 that the network declares unavailable. `sink_178` has no other access and no pipe for linepack storage. The 29-node sector of node 110 has no injection and its other three connections are closed. The first decision by group, with valve 375 open, leaves five outlets with positive withdrawal without any feeding path. Activating nodes 28 and 110 is sufficient to restore the paths in this graph approximation. This check computes neither flow rate nor pressure. The CDF identifier `valve_22` is absent from the network. [Cut Certificates](../../../../../../scripts/r08-4197/structural.md) · [Minimal Choices](../repair/README.md)

Across the entire corpus, 2,859 cases are excluded at equilibrium or in daily cycle with isolated linepack restitution. If the period starts with available linepack and may end with less gas, 16 nominations `cold` remain undecided at the 24-hour local control. Case `hot_2476` remains excluded, as its withdrawal at outlet 178 is positive. Qualifying these 16 cases requires their initial conditions and their own balances. [Nominations](../../../../../../scripts/r08-4197/nominations.md) · [Autonomy by Linepack](../../../../../../scripts/r08-4197/inventory.md)

## Calculation choice

The model retains gas through global quantities from eleven sources, the Papay EOS, 281.15 K, viscosity fixed at 1.1 × 10⁻⁵ Pa·s, gravity, and Colebrook-White friction. The 32 injection outlets retain their flow rates and draw gas from a source based on proximity. Published volumetric values are converted to the normal density published by the source they belong to, or, otherwise, to the methane normal density calculated by GERG-2008 at 273.15 K and 101,325 Pa. The outlet compositions are recalculated by the engine to convert their nominations. No compression operation is simulated in this case. [Initial Case Assumptions](../../../../../../back/crates/gazflow-io/src/v2/gaslib/study.rs)

The historical state N12 serves as an initial guess. Starting from its closures and setpoints, eleven pressures are tested for `source_11`, ranging from 45 to 95 bar absolute in 5 bar increments. All eleven solutions converge. The five remaining pipes exceeding the ceiling between 45 and 65 bar absolute are at zero flow within the same island. The 55 bar absolute step reduces overflows to 69 nodal ceilings and 5 pipe ceilings. At 45 bar absolute, sources and sinks fall below their minimum pressure thresholds. This search is exploratory and discrete. The [campaign N12](../../../../../../scripts/r08-4197/transit.md) documents the initial settings.

At 55 bar absolute, new setpoints are added to regulators 16, 68, and 85, and the setpoint of regulator 110 is reduced to 27.000 bar absolute. The solution provides 0,23318699 kg/s in sector 110 and 0,19758907 kg, in sector 28. The audit reduces overflows to 51 nodal ceilings, 5 pipe ceilings, and 3 signed flow minima. A simultaneous closure of regulators 1 and 2 without additional reference is rejected at `innode_1`. A trial with explicit reference is rejected at zone 689 behind regulator 31. The solver emits factorization diagnostics on certain attempts. These rejections apply to the tested settings and initial guesses.

The selected variant adds a reference of 69 bar absolute to `innode_2823` within an island of eight nodes without designation. It transmits zero flow and eliminates five pipe overflows and seven nodal overflows in the island. The benchmark closes regulators 8 and 12, stops stations 1, 2, 3, 5, 6, and 7, and modifies the setpoints of regulators 15, 16, 84, 87, and 91. The respective setpoints are 42.0, 43.2, 43.0, 17.2, and 17.5 bar absolute. A trial applying only the new setpoints to regulators 16 and 84, while maintaining the same closures, is rejected behind regulator 31. The full set of commands is explicitly defined in [the commands](commandes.json).

| Calculated operating mode | Exceeded nodal ceilings | Exceeded pipe ceilings | Exceeded flow minima |
| --- | ---: | ---: | ---: |
| Intermediate step, setpoints for regulators 16, 68, 85, and 110 | 51 | 5 | 3 |
| Retained commands, original values | 38 | 0 | 1 |
| Retained commands, study bounds | 0 | 0 | 0 |

The pressure of `sink_670` is 49.4785 bar absolute for a published ceiling of 13.01325 bar. Regulator 1 is in internal bypass mode and delivers −0,0236975 kg/s, with a published minimum of zero. In the derived test, the ceiling of the first outlet increases to 50 bar absolute and the signed minimum of the second device is set to −1 kg/s. The manifest covers **38 nodal ceilings and one flow rate bound**. The audit further identifies 106 control or observed direction discrepancies affecting 85 out of the 413 selected CDF groups, including changes on the 28th and 110th groups.

| Book | Mass flow rate (kg/s) | Upstream pressure (bar abs) | Downstream pressure (bar abs) |
| --- | ---: | ---: | ---: |
| 28 | 0.19758783 | 37.47597 | 12.01325 |
| 110 | 0.23318699 | 48.49089 | 27.00000 |
| 100 | 0.23318699 | 27.00000 | 11.56325 |

The external boundaries of 421 and 422 are respectively at 7.10529 and 7.10641 bar absolute. These values fall within the indicative ranges of the [local calculation](../repair/README.md), established with a homogeneous gas. On the sector side, pressures amount to 11.55014 and 11.55199 bar absolute. Opening a valve would thus alter the hydraulic balance. The two valves remain closed in the selected scenario.

The maximum nodal residual is 1.28 × 10⁻¹¹ kg/s and the maximum delivered flow defect is 6.40 × 10⁻¹² m³ normal/h. The difference between the actual flow of `source_11` and its nominal value is less than 1.17 × 10⁻¹² kg/s. The net flows for references `innode_2274` and `innode_2823` are zero. The maximum residual of momentum in the pipes is 8.69 × 10⁻⁸ Pa. The values used to adjust the limits originate from this calculation.

## Audit and limits of the proof

The [reader](audit.py) restarts the topology, pressures, and nominal flows from the XML files pinned to it. It checks coverage, continuity at each node, delivery, and nominal flows on all boundaries, including the resulting flow from `source_11`. All other pressure references must remain with zero net inflow. To verify pipe calculations, the reader retrieves the densities computed by the solver and separately recalculates the Colebrook-White friction using dichotomy and the momentum balance with gravity. This check covers the 4,292 parcels. It reuses the solver's density and does not independently validate its gas model. The audit thresholds are 1 Pa for bounds, 10⁻⁸ kg/s for flow limits, and 0.1 Pa for pipe equation residuals. The balance and service tolerance is set to 10⁻¹² times the total injected mass flow rate.

Compliance with **origin bounds** is verified before replay under study bounds. The new calculation exactly reproduces the pressures, flows, and injections from the first run, and the study audit accepts it. [Study bounds manifest](bornes.json). Command deviations are all reported relative to the same initial choice by group, with decisions that either close or enforce a direction. The [CDF record](ecarts-cdf.json) preserves the 413 references and deviations per component. Expanded bounds are derived from the already-calculated case and rounded to the next multiple of 1 bar or 1 kg/s. This is a derived scenario, adjusted at a single calculated point. Study values have no component qualification. They enable distinguishing between calculation success, declared admission domain, and deviations revealed by the original corpus.

The [passive substitution benchmark](../../../benchmarks/gaslib4197-passive/README.md) follows a different protocol. It retains 4,197 nodes and removes 132 active components, replacing them with boundary conditions. It tests system size and passive hydraulics. This scenario preserves the 4,466 connections, models regulators, and maintains original nominations at all outlets.

## Daily transient

The test starts from the accepted state within study limits. It applies the sinusoidal modulation C05 to ±10% on withdrawals, with hourly values and linear interpolation. Imposed injections and the pressure of `source_11` are preserved. The calculation uses TR-BDF2, with time steps of up to 300 s, and reduces the mesh to 256 parcels per pipe. Node pressures and pipe upper bounds are controlled at each accepted time step end. At **15 900 s**, the first time this control fails, two nodes are below their study minimum. The pressure minima are those from the original corpus. This result excludes pressure hold during the day.

The calculation reaches **86 400 s and the 24 hourly milestones** in 302 accepted time steps, with 10 rejections and 614 implicit stages. Integration takes 263.06 s under a two-CPU quota. The signed internal cumulative balance amounts to +7.514 × 10⁻⁸ kg, below the final threshold C05 of 10⁻⁷ kg. The absolute maximum defect per time step is 2.687 × 10⁻⁹ kg. The sum of the published linepack, the negative of cumulative exchanges, and the negative of the initial inventory yields a final defect of +4.983 × 10⁻⁸ kg. The same reconstruction exceeds 10⁻⁷ kg in absolute value at 82 time step ends, reaching a maximum of 3.407 × 10⁻⁷ kg at 5 381.25 s. These deviations are measured on double-precision published values. Threshold C05 applies to the cumulative internal balance at the final milestone.

In total, 212 time step ends fall outside study bounds. Up to six nodes are below minimum and 17 are above upper bounds. The 17 upper bound exceedances persist at 24 hours. All pipes remain below their upper bounds at time step ends. The flow rate of pipe 110 varies between 0.20985 and 0.25657 kg/s.

Relative to the start, the inventory decreases by **556.249 t** to its minimum at 33 300 s. It then exceeds the initial inventory by 432.796 t at 76 200 s and ends at **+316.224 t**. The numerical balance and the inventory variation respond to two distinct questions. The result covers the full day and its mass balance, with a pressure rejection and a final inventory different from the initial value. The temporal control applies to time step ends. It does not perform a client- or equipment-level audit at implicit stages. [Numerical Synthesis](resultats.json) · [Observations of the 302 time step ends](pas-journee.json)

![Inventory and nodes with pressure deficiency at the 302 time step ends](journee.svg)

The subpressures appear at the end of time steps on 114, from 4 h to 25 h 13 h 40. The superpressures appear at the end of time steps on 98, from 16 h to 24 h. These time periods define the observation windows. The exact time at which a transition between two time steps occurs remains unknown. The [plot script](figure.py) uses only the published observations. To replay, execute `python3 -B figure.py > journee.svg` from this directory.

## Reproduction

From the repository root, set `DAT` to the intact local corpus and `OUT` to a new directory specified by an absolute path. The archive contains the hydraulic starting state from N12, with 4 197 pressures, 4 466 flow rates and 755 values at interior faces. Its SHA‑256 is `5efe07df74dd493e01e1eb97aeabdc60807fcea7d95fb5182cafbff0fc67ada5`. It can also be reconstructed with `python3 -B "$a/amorce.py" "$N12_LOG"` from the log of the [historical reproduction](../../../../../../scripts/r08-4197/transit.md#reproduction).

```sh
a=docs/science/validation/transient/c05/echelle40
python3 -B "$a/audit.py" "$DAT"
gzip -dc "$a/amorce-n12.json.gz" > "$OUT/amorce-n12.json"
```

The [benchmark Rust](../../../../../../back/crates/gazflow-io/examples/echelle40.rs) runs in the backend container under quota. Inputs and the corpus remain read-only. The command accepts an optional last argument for bound modifications, followed by `jour` to attempt profile C05 at 24 h. The audit separately preserves solver rejections, original overflows, and those below study limits.

```sh
docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  set -eu
  cargo build --locked --release -p gazflow-io --example echelle40
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes-55.json" /preuve/amorce-n12.json /preuve/etape-55.json
'
python3 -B "$a/amorce.py" "$OUT/etape-55.json" > "$OUT/amorce-55.json"

docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes-intermediaires.json" /preuve/amorce-55.json /preuve/intermediaire.json
'
python3 -B "$a/amorce.py" "$OUT/intermediaire.json" > "$OUT/amorce-intermediaire.json"

docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  set -eu
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes.json" /preuve/amorce-intermediaire.json /preuve/original.json
  "$bin" "$a/commandes.json" /preuve/amorce-intermediaire.json /preuve/rejeu.json "$a/bornes.json"
'
python3 -B "$a/audit.py" "$DAT" "$OUT/original.json" > "$OUT/audit-original.json"
python3 -B "$a/audit.py" "$DAT" "$OUT/rejeu.json" --verdict > "$OUT/audit-rejeu.json"
DAT="$DAT" E40_ORIGINAL="$OUT/original.json" E40_REPLAY="$OUT/rejeu.json" \
  python3 -B -m unittest discover -s "$a" -v
```

For the transient run, add `jour` after the manifest and write the result to a separate file.

```sh
docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  bin=target/release/examples/echelle40
  a=/app/docs/science/validation/transient/c05/echelle40
  "$bin" "$a/commandes.json" /preuve/amorce-intermediaire.json /preuve/jour.json "$a/bornes.json" jour
'
python3 -B "$a/audit.py" "$DAT" "$OUT/jour.json" > "$OUT/audit-jour.json"
```

The audit verdict under published bounds is negative. The option `--verdict` sets 2 on a rejected point. A rejected calculation trace can still be exploited even if the Rust process produced its JSON without launch errors.

The eight dedicated checks pass, as do the Python regressions for sectors, cuts, and inventories, and Clippy strict on the Rust benchmark.
