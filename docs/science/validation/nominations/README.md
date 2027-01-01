# Complete nominations

The table shows the state as of December 6, 2026, with the current balance filter and search order. The [replay of December 6](#replay-of-december-6-2026) traces the evolution of results during the improvement campaign.

The file `.scn` fixes the flow rates at all boundaries. The published GasLib nominations (40, 135, 582) are studied with the `anchor_covers_fuel` option of acceptance tests: the flow rate from the source serving as a pressure boundary may exceed its nomination by at most the combustible gas at the stations, which is not included in the nomination (`nomination ≤ débit ≤ nomination + combustible`). The report publishes the deviation of this entry from its nomination, in kg/s and relative terms (`outcome.evidence.fuel`). The GasLib-11 demonstrations retain all fixed flow rates (option absent, `fixed`). The JSON acceptance tests specify the initial search pressure, gas properties, initial controls, file `.cdf` and the order of its decisions, the fuel option, the seed, and the budgets. The overall result contains the bounds, margins, best available candidate, settings, and data fingerprint. [Verdicts meaning](../../model/08-nova.md)

| Case | Verdict v2 and proof level |
|---|---|
| GasLib-11, day | `Feasible` with `entry01` and with `entry02`, from the first nonlinear trial, both stations are in forced bypass. Example `nominated_study` proposes 9 configurations (service, forced bypass, and shutdown for each station). Shutdown of station 2 isolates part of the outputs, and the balance of this component rejects the configuration before IPOPT. At the intermediate benchmark, before ranking, the verified point was obtained at the 5th of the 9 configurations. |
| GasLib-11, peak | `Feasible` with `entry01` and with `entry02`, from the first configuration. Both stations are in service and the machines maintain their envelope. |
| GasLib-40, nomination provided | `Feasible`. Hydraulic replay with calculated setpoints, 32 boundaries and 502 margins. Maximum deviation of nominated flow rate of 1.42 × 10⁻¹⁴ kg/s. GasModels.jl independently provides a point within the same bounds with a maximum balance error of 2.84 × 10⁻¹⁴ kg/s. |
| GasLib-135, nomination provided | `NotFound`. A configuration (all stations in bypass), the anchor covers the fuel (zero here, stations are in bypass). Best sum of 0.0794 (0.1034 before the option) to 160 as at 2 000 iterations, two starts, IPOPT status 0: the remaining deficit pertains to the minimum flow rate of `source_3`. The other bounds are held at 10⁻⁹ close. The drop of 0.1034 to 0.0794 does not come from a physical relaxation (the fuel is zero): the order of constraints has changed, and IPOPT stops at another local steady-state point. On the same station commands, GasModels.jl/IPOPT terminates at `LOCALLY_INFEASIBLE`. These two local searches leave the global feasibility open. |
| GasLib-582, `mild_618` | `NotFound`. Among the 76 published combinations (4 × 19, launch of `--published-only`), 12 are rejected by a component balance, 58 by capacity cuts, five reach IPOPT without a verified point, and one remains blocked at the assembly of an active station with a short-circuit. The best normalized sum is 1.926100. The lower sums of intermediate benches (best 0.230036) correspond to points violating nominal flows, as shown by the [capacity check](#check-of-capacity-cut-on-dg_1d3-dg_2d1_4). [Bench and history](../diagnostics/gaslib582-nomination-feasibility/) |

The two demonstration scenarios used by the benchmark remain under `front/src/fixtures/gaslib11/`. The [server catalogue](../../../architecture/demo72.md) embeds identical XML files for HTTP and CLI studies. The day scenario takes the flows from GasLib-11 (a total of 300 000 m³/h). The peak scenario assumes inflows of 589 000 m³/h entered (107, 102 and 380 thousand m³/h) for 587 000 outflows: the difference covers the combustible gas at the stations, as the fixed flows leave no margin. It requires at least 46 barg at `exit01`. Beyond 47 barg, `entry02` exceeds the allowed 70 bar. At 45 barg, a CS02 machine drops below its minimum speed. The stations have no internally declared bypass. Example `nominated_study` proposes for each station the service (control sheet), forced bypass, and shutdown; the ranking fixes the order of trials and the first verified configuration ends the search. The report (`attempts`) retains each examined configuration and the reason for its rejection. The number of rejected trials are search diagnostics, sensitive to the configuration and the starting point.

The 40- and 135-node studies use the ideal gas model with Nikuradse friction parameters from the L5c WP oracle. In both models, each station is bypassed. The Julia comparator reads independent cases, restores original flows at all inputs, releases pressures at their terminals, and checks the balance and limits at its point. Absolute pressure may differ when multiple positions within an interval are admissible. [Oracle Results](gasmodels-results.json) · [Julia Adapter](../../../../back/oracles/gasmodels/full_nomination.jl)

The 582-node study uses Gaz H at 288.15 K and a reference atmospheric pressure of 101 325 Pa. The normal density for recovery is 0.82 kg/m³, corresponding to source 14. Local values declared in the import remain prioritized. The search uses a GERG table in pressure and temperature, and the verifier uses GERG directly. The acceptance test reuses the commands declared in the L5c station study and the decisions from `.cdf`; the previous topology "reconfigured" (five manually closed valves), which was not part of `.cdf`, is removed. The acceptance test and intermediate benchmarks from the campaign use 160 iterations and two starts. The historical diagnosis indicates measurement conditions at 2,000 iterations. [Hydraulic Study with Fixed Controls](../diagnostics/compressor-bypass-582/)

## GasLib-11 demonstrations in the interface

The [startup path](../../../quickstart.md#4-validate-a-nomination) and the `nominated_study` research bench share the two naming files and the [initial study commands](../stations/gaslib11-service.json). These commands were selected for the study. A starting pressure of 60 bar absolute is used for the search. The replay enforces the pressure obtained by optimization and verifies the flow at this boundary.

| Parameter | Interface, API v2, and `gazflow-back run` on export | Example `nominated_study` |
|---|---|---|
| Gas model at 288.15 K | G20 selected, pure methane, GERG-2008, and Colebrook-White friction | Ideal gas, γ = 1.3, normal density of 0.785 kg/m³, and Nikuradse friction |
| Reference and configurations | `entry01`, two options per station, four combinations | `entry01` or `entry02`, shutdown also proposed, nine combinations |
| Day and peak | Check points performed for both cases with G20. With the default gas H, the daily period is verified while the peak period remains without any check point in this budget. | Check points performed with both references for the [daily recipes](gaslib11-jour.json) and [peak recipes](gaslib11-pointe.json). |

At import, the normal volumes from the file are converted into mass flow rates according to the [declared density by GasLib-11](../../model/00-conventions.md#normal-flows-and-gaslib-data). At peak, a difference of 2,000 m³/h corresponds to `2 000 × 0,785 / 3 600 ≈ 0,436111 kg/s` of fuel. During the daily period, this deviation is zero. The volumetric flows restored by replay depend subsequently on the normal volumetric mass of the selected gas. Compare the balances in kg/s.

The [HTTP demonstration test](../../../../back/crates/gazflow-server/tests/api_v2.rs) verifies the fuel at a precision of 10⁻⁶ kg/s, margins according to the model tolerances and the GERG direct replay outlet pressure. It uses coefficient 1, fixed flows, seed 421, and at most two starting points. A search without verified points leaves feasibility open.

### Read pressures and reproduce the calculation

The pressure margin is the difference `p − p_min` for a lower bound and `p_max − p` for an upper bound. At each point, the table retains the smallest signed margin within each constraint family (`nominated_pressure` and `node_pressure`). The tolerance control remains that of the [validator](../../model/08-nova.md). The table uses the unrounded result values before conversion to bar for display.

In the [demonstration peak](../../../testing/calcul-pointe.json), the requested lower bound at `exit01` equals 4,701,325 Pa after conversion from 46 barg. A pressure of 4,729,003.95 Pa leaves approximately 27,679 Pa. The margin of 246,157 Pa at `exit02` and `exit03` relates to the minimum network pressure of 4,000,000 Pa. The [result capture](../../../assets/marges-nomination.png) allows retrieving both readings.

The [Rust HTTP and CLI test](../../../../back/crates/gazflow-server/tests/stationary_service.rs) compares results, including hydraulic replay, after normalizing random identifiers. The [browser path](../../../../scripts/test-calculation-browser.cjs) compares the HTTP request content against the pre-processed export before calculation. These checks rely on the same engine. [Command and limits](../../../quickstart.md#run-calculations-from-the-command-line)

## Selection of component from GasLib files

The `.cdf` format publishes selection groups and the open states of facilities. When present, `mode` enforces active service or bypass. In its absence, the study may examine both modes compatible with the network and the specified controls. `flowDirection` constrains the bypass of a regulator or a station. The declared direction for a standard valve remains in the file, and its hydraulic control represents only opening or closing. For an active station, `config` may limit selection to a configuration defined by `.cs`. Without `config`, compatible configurations reuse the service control from the study. Groups with validity conditions require a prior selection. [Schema CombinedDecisions](https://gaslib.zib.de/schema/CombinedDecisions.xsd)

The GasLib-582 published file contains four decisions for `dG_1` and nineteen for `dG_2`, totaling 76 published decision combinations. It specifies the opening and direction of bypasses. The study's recipe provides service setpoints, and station variants use the `.cs` identifiers. With these setpoints, `dG_1` retains four alternatives and `dG_2` accounts for 97. Regulators outside the file's groups each have an active alternative if a control is specified, as well as a bypass when the network declares it. The initial identifiers remain those of the published decisions. Additional variants carry a suffix identifying the added control. The search budget remains that of the recipe.

The test on GasLib-4197 isolates regulators 44 and 45 from `dG_19/dG_19_d_1` selection. `.cdf` imposes their bypass in the direction of the link, and `.net` declares an internal bypass for each. The test verifies both directional controls.

## Replay of December 6, 2026

On GasLib-11, the four studies-day and peak with `entry01` and `entry02`-achieve a verified point on the first nonlinear iteration. Both stations are forced into bypass during the day and in service during peak. GasLib-40 retains its verified point. GasLib-135 remains at `not_found`, with the same normalized sum of 0.079374.

For `mild_618`, the table follows the 76 combinations of `.cdf` with the recipe controls, 160 iterations, and two starts. Each sum is a local minimum among evaluated configurations. Filters modify this set at the last reading.

| Benchmark status | Phases 1 computed | Best sum of violations | Verdict |
|---|---:|---:|---|
| Base `5cb79a9`, same budget | 4 | 110.756679 | `not_found` |
| Fixed losses of regulators (A1) | 16 | 0.362997 | `not_found` |
| A1 and island treatment (A2) | 52 | 0.230036 | `not_found` |
| Integrated search, `--published-only` | 5 | 1.926100 | `not_found` |

With A1 and A2, 12 combinations are rejected by component balance and 12 block at the preparation of an active station whose two ports have the same pressure in the contracted graph. In the integrated search, 12 are rejected by component balance and 58 by capacity cut. Of the six remaining, five reach IPOPT and none provide a verified point. The last one (`dG_1=d1`, `dG_2=d3_5b_2s`) preserves the blockage of the active station short-circuited. The best configurations of the A1 and A2 benchmarks are each rejected by a capacity cut, with an incoming deficit of 8.555 kg/s in the zone including `sink_122`. The verdict remains open for the other commands and modes.

The values of `mild_618` are found in the acceptance tests of the storage facility (`gaslib582.json` and its controls, e.g. `nominated_study`). Those of `mild_2` and `cold_5`, the budget of 24, nonlinear searches, and the expanded exploration values of `mild_618` (1 216, 1 117, 99 and 0.449015) come from field measurements, neither the acceptance test nor the output being versioned or archived: they are not reproducible in their current state. The acceptance test `gaslib582.json` additionally applies a common setpoint of 35 bar (`regulator_pressure_pa_abs`) to those 23 regulators for which neither the controls nor the `.cdf` specify otherwise. This is a study hypothesis, not published by GasLib.

### Check of capacity cut on `dG_1=d3`, `dG_2=d1_4`

The `--explain-screen dG_1=d3,dG_2=d1_4` option of `nominated_study` (with `--published-only`) executes phase 1 on a configuration that is excluded by the balance filter via a cut; it then brings each arc of the cut closer to the lines known by the nonlinear problem. By flow-cut duality, if the cut is exact, the phase 1 point violates the flow bounds of the cut for at least its deficit. The phase 1 of this configuration returns the normalized sum of 0.230036 (flow scale of 209.593 kg/s).

The cut zone includes `sink_122`. Decision `d3` shuts down `valve_7`, and `valve_10` allows no flow in (`flowMax` zero from `.net`; the filter retains a tolerance of 1e-6 kg/s). No source in the zone provides any flow (nomination zero) and `sink_122` requires 8.555105 kg/s. Flow rates in kg/s, counted in the direction where the bound is saturated:

| Cut arc | Filter inlet node | Value in phase 1 | Violation reported by the NLP |
|---|---:|---:|---|
| `sink_122` (required withdrawal) | 8.555105 | 7.764349 | 0,790757 (`maximum nominated flow`) |
| `source_5` (maximum supply) | 1e-6 | 1.261870 | 1,261870 (`maximum nominated flow`) |
| `source_6` | 1e-6 | 1.261148 | 1.261148 |
| `source_9` | 1e-6 | 1.262012 | 1.262012 |
| `source_10` | 1e-6 | 1.271386 | 1.271386 |
| `source_16` | 1e-6 | 1.261148 | 1.261148 |
| `source_17` | 1e-6 | 1.261870 | 1.261870 |
| `sink_18`, `sink_19`, `sink_20`, `sink_111`, `sink_112` (maximum supply) | 1e-6 each | 0.039059 ; 0.039055 ; 0.039076 ; 0.039059 ; 0.039055 | Same values (`maximum node flow` and `maximum nominated flow`) |
| `valve_10` (maximum inlet) | 1e-6 | -0.010390 (outlet) | None (bound respected) |

The sum of cut violations is 8.5655 kg/s for a declared deficit of 8.5551 kg/s. The difference of 0.0104 kg/s is the outlet flow rate through `valve_10`, which is released by phase 1. Each saturated arc in the cut thus corresponds to a bound known by the NLP: the filter is correct on this configuration, and the best sum of 0.230 is achieved at a point that violates the nomination flow bounds, not at an admissible point. Phase 1 also violates a pressure bound at `sink_122` (normalized value 0.300).

Two other nominations have been evaluated with the same physical recipe and the same IPOPT settings. The budget of 24 nonlinear searches is sufficient to exhaust all configurations surviving the filters in both cases. All published combinations have a reason recorded in the log. For `cold_5`, the three assembled searches terminate locally and no combination blocks at assembly.

| Nomination | Combinations examined | Rejections by balance or capacity | Assembly blocks | Phases 1 computed | Verdict |
|---|---:|---:|---:|---:|---|
| `mild_2` | 76 | 67 | 2 | 7 | `not_found` |
| `cold_5` | 76 | 73 | 0 | 3 | `not_found` |

On `mild_618`, the expanded exploration discovers 1,216 combinations within the planned ceiling. The filters exclude 1,117 of them. Among the 99 ranked, 76 are passed to the nonlinear calculation within the recipe budget, of which 12 remain blocked at `compressorStation_1` assembly. The remaining 64 achieve a local solution without a verified point. The normalized best sum is 0.449015, achieved at the 32nd ranked trial, with `compressorStation_1` and `compressorStation_5` in `config_2`. The verdict is `not_found`. The report lists the 23 ranked candidates left pending and the truncation of the discovery.

## Reproduction

Since the root of the deposit, these commands compile and execute searches using the pinned corpus. The option `--binary` accepts the executable from a compilation `--release`.

```bash
./scripts/fetch-import-corpus.sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-io --test l9_nomination
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-server --features nlp-ipopt --test api_v2 nova_demos_are_verified_with_the_front_bypass_alternatives
docker compose run --rm --no-deps -T back cargo build --locked -p gazflow-io --features nlp-ipopt --example nominated_study
docker compose run --rm --no-deps -T back python3 /app/scripts/validate-nominations.py
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib11-jour.json --anchor entry02
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib582.json
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib582.json --published-only
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib582.json --published-only --explain-screen dG_1=d3,dG_2=d1_4
```

The first launch at 582 nodes includes the variants of components and counts them in `decisions.equipment_variants`. The `--published-only` launch applies the recipe commands to only the decisions of `.cdf`, to replay the family of 76 published combinations. Both reports preserve the number of published combinations and the details of the actually examined attempts.

The oracle uses the pinned Julia project by LV. The JSON output summarizes the balances and bounds at the current point. A local resolution failure retains its status.

```bash
docker build -t gazflow-lv-gasmodels:0.13.4 -f back/oracles/gasmodels/Dockerfile back/oracles
docker run --rm --network none -v "$PWD/back/oracles/gasmodels:/src:ro" -v "$PWD/docs/science/validation/stations:/cases:ro" --entrypoint julia gazflow-lv-gasmodels:0.13.4 --startup-file=no --project=/oracle /src/full_nomination.jl /cases/v4_gasmodels_gaslib40/case.json /cases/v4_gasmodels_gaslib135/case.json
```
