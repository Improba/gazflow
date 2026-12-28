# B14 · Search for controls on GasLib-135

## Starting point and criteria

The three initial [B14 runs](journee.md)-nominal, peak, and unavailability-fail to achieve steady-state initialization on 135 nodes. Linear search no longer reduces the pressure residual, and pseudo-transient continuation also fails. No time step from these days has been accepted. This failure does not prove the impossibility of compression on this network.

The research benchmark preserves the complete network, the synthetic ideal gas, machine limits, profiles, and B14 criteria. No equipment settings originate from an operational installation. The 135 nodes, 141 pipes, 29 stations, and compression maps come from [GasLib](https://gaslib.zib.de/), public data from the project authors, under license [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). See [Pfetsch et al., ZIB Report 12-41, 2012](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf). The fingerprints of files `.net`, `.cs`, and `.scn` are those of the [steady-state comparison](../../stations/v4_gasmodels_gaslib135/case.json).

## Transfer direction and gas selection

Removal of the `compressorStation_2` station isolates `source_4` and `sink_71`. The compression link is oriented from `sink_71` to `innode_1`. At equilibrium, the export flow rate through this branch equals the injection at `source_4` minus the withdrawal at `sink_71` and the fuel drawn at this node. Based on the initial state, before fuel consideration, the flow rate is `0,4 × (143,916667 − 8,722222) ≈ 54,077778 kg/s`. This sign is consistent with active compression. It does not guarantee the feasibility of the machine operating point. In transient mode, the variation of the linepack in the branch pipe also occurs.

The [passive independent case pandapipes](../../cases/v4_pandapipes_gaslib135/README.md) provides another injection distribution for the withdrawals published with the six sources set at imposed pressure. On this case, the [signed cut](../../cases/v4_pandapipes_gaslib135/reduction.json) yields +42.444075 kg/s at station 2 and −23.309693 kg/s at station 27. A negative flow rate in bypass remains possible. Conversely, maintaining a compression station requires a strictly positive delivered flow rate, positive shaft power, and positive fuel drawdown, along with margins and machine balance. The 28 other stations remain in bypass. The pressures from the passive test and their bypass flows do not constitute any reference for active compression operation.

A normal density of 0.785 kg/m³ at 273.15 K and 101 325 Pa fixes the specific gas constant of the ideal gas. The ratio of specific heats remains at 1.3. Line and ambient temperatures are 288.15 K, the PCI is 50 MJ/kg, and Nikuradse friction is applied. The gas model and engine tolerances remain identical for all candidates.

## Bounded search

The [Rust module](../../../../../back/crates/gazflow-io/tests/support/active135.rs) defines ten candidates prior to computation. Table `CANDIDATES` lists, in order, the global factor, the absolute pressure in bar at `source_1`, the rotational speed in tr/min of `compressor_2` in `config_1`, and the base non-multiplied flow at `source_4` in kg/s. The identifiers range from 0 to 9. Identifier 10 reproduces the initial conditions of the first attempt.

The injection bases of sources 2 to 6 are rounded from the passive case and then modified to test the compression branch. They respectively amount to 124, 70, the candidate value, 199 and 299 kg/s. In unavailability, source 2 provides zero and source 5, directly connected by `pipe_7`, takes a base of 323 kg. The transfer of this feed is an explicit synthetic assumption. The global factor multiplies these five injections and withdrawals. Source 1, operating at imposed pressure, ensures the complement. The bounds of each source remain controlled.

The first steady-state triage uses one cell per pipe and a cold start. For each initial operating mode, the first three confirmed cold starts with mesh sizes of up to 2 km are sufficient to stop further confirmations, while continuing the coarse triage. After a failure on the fine mesh, a cold start from the solution with all stations in bypass is attempted for diagnostic purposes. The initial reference case is systematically subjected to the three trials. The nominal and peak variants begin from the same equilibrium. Daily validation then requires the three separate integrations, on the fine mesh and at cold start.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::search -- --ignored --nocapture --test-threads=1
```

Launch the command from `/app/back` within the calculation container of the benchmark. Each line `B14-SCREEN` provides the variant, the candidate, the mesh, the presence of an initial state, and the initial control result. A success at this stage does not qualify for 24 hours. The requirements of [day B14](journee.md) remain fully applicable.

The selection rule, established prior to daily integrations, retains the first candidate by increasing identifier accepted at cold start on both the nominal and unavailability meshes. A limited success at bypass start remains a diagnostic. The [initial triage reader](check_screen135.py) also requires the presence of the original trials. From the root of the repository, with the journal path in `JOURNAL`, launch the following verification.

```sh
python3 -B docs/science/validation/transient/b14/check_screen135.py "$JOURNAL"
```

## First series and second hypothesis

Out of the 26 resolutions in the first series, no initial equilibrium was retained. Among the worst residuals reported, 19 pertain to the machine speed equation, six to the station control, and one to the balance at `source_4`. These diagnostics are insufficient to isolate a single cause. Both initial runs of the reference case-using fine mesh, cold start, and bypass-fail in both variants. This result is recorded even though a second control successfully converges.

The second series exploits the fact that station 2 separates two components. To impose the discharge pressure, the network pressure reference is placed on the suction side at `source_4`. In the opposite direction, the reference is kept at `source_1` and the suction setpoint is imposed. These assumptions avoid prescribing both pressures within the same component. The first group thus allows the branch supply to vary with demand. The injection bases of the other sources are preserved, and that of `source_1` is set to `863,5 − (323 + 70 + 299 + base_4)` kg/s before multiplication by the factor. The 863.5 kg/s corresponds to the sum of the published withdrawals.

The `PRESSURE_CASES` table fixes twelve candidates. Each row cites the identifier of the first series from which it inherits the distribution of withdrawals and base injections. Candidates 11 to 16 vary the pressure at `source_4` from 48 to 50 bar absolute and the discharge setpoint from 61 to 63 bar absolute. Candidates 17 to 20 keep `source_1` at fixed pressure and target suction pressures of 46 or 48 bar absolute. Candidates 21 and 22 serve as reference cases with `source_4` at 47 bar absolute and a nominal speed of 7,000 rpm. In this table, zero indicates a quantity not imposed. No physical pressure takes this value.

The two meshes and the cold start selection rule remain unchanged. For candidate 11, a verification at 2 km is systematic, even in case of tri failure. The reproduction commands use the distinct `B14-PRESSURE` format from the first log.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::pressure_screen -- --ignored --nocapture --test-threads=1
python3 -B docs/science/validation/transient/b14/check_screen135.py "$JOURNAL_PRESSION" --pressure
```

The public catalog `.cs` assigns to `drive_2` a first consumption coefficient of 0.01 and two zero coefficients. Applying the [motor reading convention](../../../model/04a-drives.md), the nominally calculated chemical power is independent of mechanical load. These coefficients allow no industrial energy interpretation. Sign, balance, and bench power checks remain required.

To control the order of magnitude independently of Newton's method, candidate 11 assigns at the initial time a net fuel supply from `0,4 × (100 − 40 × 0,785 / 3,6) = 36,5111 kg/s` to the station. Neglecting only for this estimation the pressure drop in the short feed pipe, the suction pressure is 50 bar absolute and the volumetric flow rate is approximately 0.9943 m³/s. For a discharge pressure of 61 bar absolute, the isentropic head `γ RT [(61/50)^((γ−1)/γ) − 1] / (γ−1)` is approximately 27.707 kJ/kg. Inversion of the [head polynomial](../../../model/turbo-gaslib.md) yields 5,329 tr/min, within the declared range of 3,419 to 11, 999 tr/min. The network calculation preserves the pipe pressure loss, the motor feed, and all operational limits. The estimated speed does not replace any control check.

## Power diagnosis on the public network

Out of 28 initializations in the second series, 19 terminate at an input power below the requested shaft power. The other nine indicate Newton stagnation. The remaining 28 are rejected. Among these nine cases, stagnation neither proves the impossibility of the sought point nor reveals a solver defect. Changing the initial guess or the linear search does not correct any actual violation of the energy balance.

The [driving mechanism calculation](../../../../../back/crates/gazflow-core/src/elements/station/drive.rs) applies the following law for a running machine. The internal speed in revolutions per second is converted to tr/min. The ambient temperature in kelvins is converted to degrees Celsius. These two variables contribute to the maximum mechanical power of the turbine. Separately, the chemical power in watts is `1 000 × (b₁ + b₂ P + b₃ P²)`, corresponding to `P` in kW mechanical power. The fuel mass flow rate in kg/s is this chemical power divided by the PCI in J/kg. See also the [driving mechanism model](../../../model/04a-drives.md) and the [GasLib station file documentation](https://gaslib.zib.de/documentation.html).

For the 29 imported training cases in this network version, these three coefficients equal `(0,01, 0, 0)`. The calculated chemical power thus amounts to 10 W for any shaft power. At the previously estimated point, the only product of isentropic height per flow rate is approximately 1.01 MW. The unit reference `drive_energy_counterexample` directly verifies at 5,300 rpm a consumption of 10 W at 10 W mechanical power and rejections at 11 W and then at 1 MW mechanical power. This threshold is a consequence of the law interpreted by GazFlow, distinct from the turbine's maximum mechanical capacity. These tests neither conclude to an error in the GasLib publication nor to a physically impossible network operation.

The public reference case `135-11` remains fixed for the three studies in the second matrix. It prescribes 50 bar absolute at `source_4`, 61 bar absolute at the outlet, and 40 % of withdrawals, with the unavailability compensation described above. The nominal daily demand and the demand during unavailability vary by ±1 %. At peak load, the maximum reaches +3 % at 6 h and the minimum reaches −1 % at 18 h. The expected rejection concerns the balance before the first time step. The first matrix, the public reference case, and the export profile V2 retain the 29 imported consumption laws.

## Derivative copy to isolate the effect of the consumption law

The twelve controls from the second series and all tolerances are preserved. In a memory copy, the sole consumption curve of `compressorStation_2/drive_2` is replaced by `(0, 3, 0)`. This assumption of constant efficiency at 1/3, with no idle consumption, provides a numerical test case. It is based on no manufacturer data. The expected fuel flow at 1 MW mechanical power amounts to `3 000 000 / 50 000 000 = 0,06 kg/s`. The unit test requires this, preserves the maximum power curve, verifies the 29 curves prior to transformation, and demands distinct SHA-256 fingerprints for the two networks converted into mass flows. The original files remain unaltered.

To reproduce the unit check and the third filter in a single log, launch the following test from `/app/back` within the calculation container of the benchmark. The reader starts from the root of the repository. The flow `B14-ENERGY` identifies the two networks, and each line `B14-DRIVE` must identify the derived copy. The absence of an acceptable candidate on both meshes yields code 1. An inconsistent log yields code 2.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::drive -- --include-ignored --nocapture --test-threads=1
python3 -B docs/science/validation/transient/b14/check_screen135.py "$JOURNAL_DERIVE" --drive
```

## Independent static verification of the Rust calculation

The [Python calculation](estimation135.py) reads the polynomials directly from the catalog, verifying their fingerprint. It retrieves the 50 and 61 bar absolute setpoints from candidate 11. For each withdrawal factor, it balances all fuel injections prior to combustion, assumes no inventory variation in the gas, and neglects the pressure drop of `pipe_125`. The isentropic height is then constant. The height map is linear in flow rate at fixed flow, directly yielding the velocity, efficiency, and mechanical power. The calculated fuel flow for the synthetic law is an additional withdrawal at `sink_71`. The complete solver remains solely responsible for achieving actual balance and satisfying all constraints across all time steps.

```sh
python3 -B docs/science/validation/transient/b14/estimation135.py back/dat/GasLib-135.cs
```

| Withdrawal factor | Delivered flow (kg/s) | Speed (tr/min) | Compression efficiency | Required shaft power (kW) | Capacity at 15 °C (kW) | Publicly calculated chemical input (W) | Synthetic fuel (kg/s) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1.00 | 36.511 | 5 329 | 0.8595 | 1 176.98 | 8 660.62 | 10 | 0.07062 |
| 1.01 | 39.930 | 5 471 | 0.8552 | 1 293.61 | 8 845.07 | 10 | 0.07762 |
| 1.03 | 46.768 | 5 789 | 0.8442 | 1 534.91 | 9 244.90 | 10 | 0.09209 |
| 0.99 | 33.092 | 5 199 | 0.8628 | 1 062.73 | 8 488.20 | 10 | 0.06376 |

These estimates provide a rough order-of-magnitude control of powers and fuel consumption. They neither predict transient extremes nor the exact hydraulic regime. They are based on the same public data and the same unit assumptions as the engine model.

## Proof and replay

The local logs from the two previous runs preserve the raw diagnostics of the first 26 attempts and the following 28. These can be re-read with `check_screen135.py`, first without any option, then with `--pressure`. Both readings must result in code 1. A new derived run's triage additionally checks the machine's flow rate, the relationship between flow, head, efficiency, and shaft power, and the calculated fuel flow derived from the PCI. Flow discrepancies are limited to 10⁻⁶ kg/s. For power calculation, the control uses either a relative tolerance of 10⁻⁹ or an absolute tolerance of 10⁻⁶ W, whichever is larger.

Every derived day first requires an admissible cold initial balance on both meshes, for the same candidate, in nominal and in unavailability conditions. A nominal day, followed by its replay, precedes all other variants. The derived copy remains distinct from the public matrix, even if it satisfies the criteria of the [Day B14](journee.md).

The [independent control of withdrawals](nomination135.md) brings the 7,425 hourly values from the daily unit and flow nomination XML file into alignment.
