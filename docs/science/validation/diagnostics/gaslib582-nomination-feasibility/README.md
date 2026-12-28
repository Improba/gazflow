# Feasibility of the published nominations of GasLib-582 (`mild_618`) and GasLib-135

Study of 6 in December 2026, based on `e54e9dc`. The initial assessment is reported in the [work packages plan](../../../../plans/plan-noyau-v2-lots.md) and in the [README of nominations](../../nominations/README.md): status `not_found`, with a normalized sum of violations of 2.41 on 582 and of 0.103 on 135.

## Verdict

With the discrete decisions established by our study, `mild_618` is not feasible within our model. This verdict does not apply to the problem addressed by GasLib. The identified cause lies in the discrete decisions: our study fixes decisions that the reference solution leaves free. This applies to valve states, the operating mode of the 21 internal bypass regulators, station configurations, and one configuration is even outside the published admissible set. A second structural cause is that combustible gas is drawn from nominations that are balanced without including it. Data reading is correct. The local optimizer is only second-order responsible, as it does not select the discrete decisions. We do not know whether `mild_618` is feasible: no public source provides a status for this nomination.

## What the literature says

- Nominations are not guaranteed feasible. The 4227 nominations among 582 are the SN4 set by Pfetsch and al., derived from historical distributions and completed by balancing. On the original OGE network, 694 are proven infeasible by MILP, 3510 are feasible, and 23 remain undecided. GasLib states only that feasibility of deformed instances is "comparable" to that of the original. The 95% set exists because these nominations are difficult to solve ([GasLib, Data 2017, §2.1.6](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf); [Pfetsch et al., ZR-12-41](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf)).
- The reference method has two stages. The first stage (MILP, MINLP, RedNLP, or MPEC) selects all discrete decisions: valves, active/bypass/closed modes of regulators, station configurations. A detailed NLP then fixes these decisions and minimizes weighted deviations. This NLP uses bilinear maps with training, a smooth approximation of the Prandtl-Colebrook equation, and constant-temperature AGA compressibility. A non-zero deviation "provides no decisive information" ([Pfetsch et al.](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf)).
- The combustible gas is neglected in the balance equations of the reference NLP. The flows of `.scn` are fixed to exactly balance inputs and outputs. The `.net` node flow bounds are set to "very wide" values. The pressure bounds of `.scn` are cut off with those of `.net` ([GasLib §2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf)).
- The `.cdf` file for 582 restricts allowable decision combinations to 2 groups. The group associated with station 4 includes 4 decisions, while the complex of stations 1 to 3 includes 19 decisions.
- Schmidt, Steinbach, and Willert sampled 500 nominations from 582. Their first stage resolves only 394 of them, and the direct NLP produces "false infeasible" solutions ([OO 4602](https://optimization-online.org/wp-content/uploads/2014/10/4602.pdf)). Identifier 618 does not appear among the 394 (read from a poorly extracted table, unconfirmed).
- 135 is a manually constructed network with no claim to realism, featuring a single nomination and no assertion of feasibility. GasModels-type studies solve an optimal flow at free injections: they do not validate nominations ([arXiv 2308.13009](https://arxiv.org/pdf/2308.13009)).

## Comparison

| Point | Reference model (ZIB/FAU) | GazFlow (published study) | Difference | Measured effect |
|---|---|---|---|---|
| Valves | free, chosen within `.cdf` | 5 manually closed valves (`valve_1, 9, 10, 20, 25`), all others open | combination outside `.cdf`. With `valve_9` and `valve_10` closed, station 4 has no upstream section (`innode_63` only touches `sink_21`, nominated at 0), yet it is the only one capable of supporting `sink_122` at 74 bar | `sink_21` injects 3 kg/s and `sink_122` remains at 45 bar. With `.cdf` d4 + d2_2_1, the sum drops from 2.41 to 1.84 and `sink_122` reaches 70.5 bar |
| Regulators | active, bypass, or closed, selected | 21 out of 23 imposed as bypass, because `internalBypassRequired=1` defaults to forced bypass in the example | The flag means "bypass to represent" ([03-elements](../../../model/03-elements.md)), not "imposed bypass". The active state is infeasible: a fixed loss in `pressureLoss*` requires a reference flow | With a test reference of 100 kg/s, the sum drops to 0.50. `sink_122` (76.3 bar), `innode_3`, and the station 5 throttling are lifted |
| Configuration of complex 1-3 | one of the 19 decisions | `CV1` closed, `valve_19` open, `valve_7` open | outside `.cdf`. Among admissible decisions, d2_2_1 leaves the `innode_3` zone blocked (`valve_19` closed, only `CV2` downstream), while the zone injects 8.4 kg/s | with d2_5a_1_2, the sum reaches 0.36 |
| Stations | operation, stop, or configuration, choose | all in service, fixed configuration, flow rate ≥ 0 | station 5 in `config_3` (parallel) is not assembleable ("undetermined load sharing") | Station 5 is choked at 152 kg/s in `config_2` (E2) |
| Combustible gas | neglected in balances | withdrawn at `fuelGasVertex` while all boundaries, including anchor, are named | the nominations are balanced to within 2·10⁻¹³, and the fuel value ranges from 0.5 to 1.5 kg/s with a tolerance of 10⁻⁶ kg/s | no GasLib nomination where a gas station has a flow rate is certifiable, regardless of other decisions |
| Data reading | units 1000 m³/h normal, ρ₀ by source, bounds intersected | ρ₀ = 0.82 on the 31 sources (`.net` value), intersection `.scn`/`contractPressure*`/`.net` | none | The named bounds and those from `.net` are read correctly. Flow rate violations neither arise from a conversion nor from a node bound |
| Gas and friction | AGA, Prandtl-Colebrook smooth approximation, constant temperature | 582: GERG, Colebrook-White, 288.15 K. 135: ideal gas and Nikuradse (convention GasModels) | second order on 582. On 135, the ideal gas is pessimistic (Z = 1) | 135 all stations in bypass: the sum decreases from 0.103 to 0.047 in GERG/Colebrook-White |
| Verdict | a non-zero local deviation is not decisive | `not_found`, without claim of infeasibility | none | consistent |

The summary "largest violations" is misleading: the phase point 1 deviates from the nomination everywhere. In E1, dozens of outputs named at 0 draw up to 11 kg/s and `source_26` injects 128 kg/s for 65.5 nominations. The L1 norm spreads out the structural infeasibility, so that dominant labels do not indicate the root cause.

## Experiments (release, 2 000 iterations, 1 start)

The modifications were temporary: acceptance tests and commands outside the depot, and two switches in the example to release the anchor flow and provide reference pressure drops for regulators. All have been removed. Five launches failed within less than one second during assembly: `config_3` at station 5, two decisions from the complex, and active regulators without reference.

| Test | Decisions | Sum | Remark |
|---|---|---:|---|
| E1 | Published acceptance test (reconfigured) | 2.41 | Reproduces the observation in 24 s |
| E2 | `.cdf` dG_1=d4, dG_2=d2_2_1 | 1.84 | `source_13` (named to 0) injects 100 kg/s |
| E4 | E2 + free anchor | 1.35 | The anchor takes over the role of `source_13`. This is a relaxation, not a test of fuel alone |
| E9 | E2 + free anchor + 21 active regulators | 0.50 | A dead-end remains around `innode_3` |
| E10 | d4 + d2_5a_1_2 + free anchor + active regulators | 0.36 | `valve_9` exceeds its flow upper bound. Station 2 carries 225 kg/s |
| 135 | By-pass, perfect gas / GERG | 0.103 / 0.047 | Only a deficit of 3.4 kg/s remains between `source_3` and `sink_95` |
| 135 | The 29 stations in operation | 24.6 (status -1) | General pumping: "all in service" is as bad as "all in by-pass" |

Each decision restored to its reference freedom reduces the sum. No test reaches feasibility. The remaining space counts 76 combinations for `.cdf`, 3²¹ regulator states, and station configurations: this is the mixed problem of the first stage of the reference case.

## SIMONE

Documented: SIMONE simulates in steady state and transient with given controls. The steady-state optimization module computes, "for given transport requirements and network maneuvers," the setpoints for stations and regulators and the internal configurations of machines. The objective is energy or its cost ([optimization](https://simone.eu/simone-simonesoftware-optimisation.asp), [simulation](https://simone.eu/simone-simonesoftware-simulation.asp)). The NSM module builds scenarios from nominations ([NSM](https://simone.eu/simone-simonesoftware-nsm.asp)). Research (Pfetsch et al., Schmidt et al.) used SIMONE as a reference model for components and as a post-hoc tool for solution validation.

Not publicly documented: the automatic selection of valve states and a formal feasibility verdict for nominations. We assume that network operation maneuvers remain user-provided data.

Thus, matching SIMONE's performance on this case requires simulating and optimizing continuous setpoints, with a provided maneuver that ensures nomination feasibility. Independently deciding on feasibility-including discrete decision choices-falls within a mixed-integer problem addressed by ZIB and FAU using MILP/MINLP. This goes beyond what SIMONE documents.

## Recommendations

1. Read the `.cdf` in the NoVa study (the `gaslib::decisions` reader exists) and create alternative groups from it. Scope: small, on the order of one day.
2. Provide an explicit semantics for combustible gas in response to a GasLib nomination-either neglect it as a reference or cover it by the anchor. Without this, no GasLib nomination with an active gas station can be certified. This is a modeling choice to be made, of the order of half a day.
3. No longer enforce bypass for regulators at `internalBypassRequired=1`. To achieve this, represent the fixed loss from GasLib (Δp constant in active mode) without an arbitrary reference flow. This is a modification of the governing law with testing and documentation, of a few days' effort.
4. Add a first discrete stage, for example a MILP relaxation of the balance and pressure drops ² on the decisions `.cdf` and the regulator modes, before the NLP. The deadlock of d2_2_1 is detected by the balance alone. Scope: several weeks.
5. For case 135, search for a mixed configuration of stations via a first-stage discrete model, and cease presenting the result "fully in bypass" as a nomination status.

## Follow-up of 6 December 2026: decisions `.cdf` and fuel connected

Recommendations 1 and 2 are implemented (commits: "Branching decisions from .cdf GasLib…" and "Bounding the anchor deviation…"). The `nominated_study` example reads `.cdf` (`gaslib::decisions::decision_alternatives`): each group becomes a group of alternatives, one alternative per decision, and the journal `attempts` tracks `choices` (group to decision). Option `anchor_covers_fuel` bounds the anchor flow by `nomination ≤ débit ≤ nomination + combustible`, both in the NLP and in replay, and the report publishes the deviation (`fuel`). The "reconfigured" acceptance test is removed. The core defect remains `fixed`.

| Test (release, 2,000 iterations, one initial start) | Sum | Remark |
|---|---:|---|
| Before: reconfigured acceptance test, anchor fixed | 2.41 | E1 |
| `d4`/`d2_2_1`, anchor fixed | 1.843 | Retrieve E2 |
| `d4`/`d2_2_1`, anchor covering the fuel | 1.348 | Retrieve E4 (1.35); best point among the 76 combinations |
| `d2`/`d2_2_1`, anchor covering the fuel | 1.681 | |
| 135, bypass, anchor covering the fuel | 0.0794 | Against 0.1034; fuel null, another steady-state point |

On the 76 combinations, 4 assemble within the NLP. The 72 other combinations fail to assemble: 60 isolate a component named without a pressure reference (closed station or valves cutting the network), 12 leave a regulator open without declared bypass (`controlValve_1`), thus active with fixed loss, which the law cannot assemble. Remaining violations at the best point: minimum nominal pressure of `sink_109` (0.187), throttling at station 5 (0.149), maximum flow rate of `controlValve_9` (0.127), minimum pressure of 0.071 (`innode_3`), minimum nominal flows at several sinks (0.053 each). The verdict remains `not_found`: the test E10 (0.36) relies on active regulators, out of reach until recommendation 3 is issued.

A coupled constraint `débit − Σ combustible ≤ max` added to the anchor without precaution has increased the sum from 1.35 to 127: when all other boundaries are fixed, the balances already imply it, and IPOPT loses its status as a constraint. It is omitted in this case (see [08-nova](../../../model/08-nova.md)). Open recommendations remain: 3 (fixed loss in GasLib in active mode), 4 (first stage discrete), and 5 (135).

## Benchmark of lot A1 with active regulators

With the versioned acceptance test in release, at two exits and 160 iterations, 16 of the 76 `mild_618` combinations assemble, compared to 4 in the previous diagnosis. The 12 rejections due to absence of flow reference disappear. The remaining 60 rejections concern components isolated without pressure reference. The best normalized sum reaches 0.362997 for `d2` and `d2_4a_4g`. The verdict remains `not_found`. On GasLib-135, the unique configuration assembles and the sum remains at 0.079374 with the same verdict.

## Benchmark of lots A1 and A2 with isolated zones

On the same 76 combinations and with the same budgets, 52 reach phase 1, i.e. 36 more than after A1 alone. The log indicates a service outage in 60 cases. The balance eliminates 12 configurations before IPOPT. In 12 others, the two ports of `compressorStation_1` belong to the same zone after link contraction without loss, which prevents its assembly in compression.

The best sum is 0.230036 for `d3` and `d1_4`. The two main violations concern the nominal maximum pressures of `source_27` (0.042053) and of `source_26` (0.041769). The benchmark took 18 min 40 s and the verdict remains `not_found`. GasLib-135 keeps its sum of 0.079374 and its verdict.
