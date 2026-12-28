# NoVa C07 · ranking of choices and steady-state replay

C07 adds two input points for `gazflow-study`. `nova::ranked::search_fixed_choices` performs the steady-state calculation under fixed commands. `nova::PreparedSearch::ranked_report`, available with `nlp-ipopt`, locally optimizes continuous variables of a previously fixed configuration. Both methods accept optional `ChoicePlan` and `Ranker`. No change in route or deployment configuration occurs.

## Contract and scope

- The application defines groups and assigns their alternatives using native `Switch` commands, specifying unavailability, fixed loads, tariffs, fuel treatment, and replay tolerances. Proposal, rejection, and path limits are explicitly defined.
- The ranking receives `gazflow-discrete-ranking/v1`, a study fingerprint with the calculation mode and parameters, identifiers, approximate weights, command incompatibilities, and potential group flow rates. The response contains the version, fingerprint, and an identifier per group. GazFlow re-solves commands from the plan. An invalid, unavailable, exhausted, or already visited response hands over to the native enumeration within the remaining budget.
- A steady-state simulation provides a continuous candidate. The independent validator re-computes the calculation using the direct EOS and checks the naming, balance, component envelopes, and fuel. A rejection is logged for the concerned combination. The best result is selected among the actually verified and evaluable points.
- The power objective is the electrical input plus the fuel flow rate multiplied by its PCI, in W. The hourly cost equals the sum of fixed loads and the two powers converted to kW, multiplied by their tariffs per kWh. A verified point lacking sufficient training data returns a verification status and an unavailable objective. The local IPOPT path retains its internal search for shaft power. Tariffs are used to rank the obtained points. The continuous minimum cost for a configuration remains to be established.
- The mixed-integer linear model of the adapter imposes one alternative per group, command incompatibilities, and, if applicable, fictitious flows from the [formulation C06](../c06/README.md). It excludes configurations already replayed. HiGHS uses a single thread, seed zero, relative tolerance zero, one second, and 128 nodes per proposal. The economic ranking provides no certified bound on hydraulic cost. The absence of a verified point describes the search result under the published assumptions and budgets.

## Reference R09

The [reference case C06](../c06/cas-r09.json) prescribes 40 kg/s at the outlet, with 3 MPa absolute at the inlet. The two nominal machines deliver the same pressure at the delivery point, 4 076 138.065 Pa absolute. Tests compare flow rate to within 10⁻⁸ kg/s and pressure to within 0.01 Pa. Variable tariffs are zero to recover fixed loads independent of 12 and 15 hourly units. The reference order deliberately attempts the backup machine first to verify the impact of budget-based ranking in a replay. Adding an isolation valve in series produces a sixth reference case with four options.

| Reference case | Full cost | Native cost under mixed budget | Mixed cost | Exhaustive / mixed replays |
| --- | ---: | ---: | ---: | ---: |
| Nominal | 12 | 15 | 12 | 2 / 1 |
| Economical machine unavailable | 15 | 15 | 15 | 1 / 1 |
| Terminal pressure minimum of 4.3 MPa absolute | None | None | None | 2 / 2 |
| Two machines unavailable | None | None | None | 0 / 0 |
| Economic machine limited to 1 MW | 15 | 15 | 15 | 2 / 2 |
| Closed valve favored by the mixed model | 12 | 12 | 12 | 4 / 4 |

The closed valve takes the top two positions in the ranking. Both proposals fail the replay. At the 1 MW ceiling, the cost for 12 cannot be retained and the backup machine's replay brings the cost down to 15. The test without SciPy recovers the native path controls and costs. These measures pertain to the number of rejections in the reference case and to the visit order.

## Public nominations

Acceptance tests and pressure, flow, and fuel limits remain unchanged. This check uses the existing enumeration path and IPOPT. Published nominations do not include tariffs from reference case R09.

| Acceptance test | Verdict after replay | Configurations examined | Entries into the nonlinear path | Fuel verified |
| --- | --- | ---: | ---: | ---: |
| GasLib-11 day | Point verified | 9 | 1 | 0 kg/s |
| GasLib-11 points to | Point verified | 9 | 1 | 0,4361111111 kg/s |
| GasLib-40 | Point verified | 1 | 1 | 0 kg/s |
| GasLib-582 `mild_618` | No point verified | 76 | 6 | |
| GasLib-582 `cold_13` | No point verified | 76 | 3 | |
| GasLib-582 `warm_95_2051` (corpus 95 %) | No point verified | 76 | 3 | |

The [mild_618 log](mild-618-journal.csv) records the 76 pairs of `dG_1` and `dG_2`, their verdicts and the reasons. There are 58 mass capacity cuts, 12 component balances, one NLP assembly failure and five local searches with no verified point. The best normalized sum of phase I violations was 0.2108398062. Case `warm_95_2051` is an official nomination from the 95 % corpus. `cold_13` retains the same 76 combinations, with 61 mass cuts, 12 component balances and three local searches with no verified point. The [MINLPLib entry for cold13](https://minlplib.org/gastrans582_cold13.html) concerns a different GAMS model and encoding. The fixed-control acceptance test below provides the first verified point for another nomination on this network.

The second run on `mild_618` retrieves the 76 decisions, their order, reasons, and the best normalized residual. On the final trial `d1/d3_5a_1`, the normalized sum of violations decreases from 13.730399 to 6.766117, still without a retained point. The cause of this numerical discrepancy remains to be determined. The journal retains the first observation.

The GasLib-582 tests use the public files from release v2 of 29 November 2021, credited to the GasLib team. The nominations specify a Creative Commons Attribution 3.0 Unported license. The log contains only derived results. [GasLib](https://gaslib.zib.de/data.html) · [Reference publication](https://doi.org/10.3390/data2040040) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

```text
f76ba873f7e1ef9ece34aed6b70ca619eb7e7b5f39ea9c29236dfd99544f5bf3  GasLib-582-v2-20211129.net
cbeba2ec201f00839c2653e4ec8e43b2fb37793f1eabc356dd68f21f5cdf98df  GasLib-582-v2-20211129.cs
0f46c55da225dabf363b9faea9b481fff1b2d6deaac12672f7ea836722b3d9ca  GasLib-582-v2-20211129.cdf
112c24b95159cbbfd4619c294c04ecf5861022ff35d9d21f63908802937aeb9a  Nominations-582-v2-20211129/nomination_mild_618.scn
eb1598e852493e73772d0f99bb0e20879a387a2f3d7cd1c4ac6efb3326191e4d  Nominations-582-v2-20211129/nomination_cold_13.scn
438639e4165c0aaa1df71d8901a620467bc107918acb45180c1431b1515a4ac8  Nominations-582_95-v2-20211129/nomination_warm_95_2051.scn
```

## Verified point on GasLib-582

The [recipe `cold_3104`](cold-3104.json) and its [initial commands](cold-3104-commands.json) use the original nomination at 100 %, five stations shut down, and imposed flows, including the anchor. The choice of setpoints is a study assumption. Search `--fixed-controls --published-only` ranks combinations by number of operational stations, then by pressure score. A budget of five calculations sets a discovery ceiling of 80. Among the 76 combinations examined, 12 fail the component balance and 55 fail the capacity filter. The first hydraulic calculation, `dG_1=d1` and `dG_2=d1_3`, yields a verified point. Eight combinations remain without hydraulic calculation. A trial with one calculation and 16 discovered combinations produces the same verified point.

### Construction and counter-tests

The 4,227 nominations from the corpus and their public variants at 95% have been used for the initial screening. A supply to `sink_122` is sought at least at 74.01325 bar absolute by separating branches limited to 71.01325 bar. Station 5 is shut down, `controlValve_21` feeds its upstream zone with zero flow, and `controlValve_6` serves the high-pressure branch. The screening prioritizes net inflows equal to zero at sources 26 and 27 and moderate transfers between zones. This is an exploration of inputs, without a reserved measurement for validation.

- On `mild_485`, the initial floating pressure at the upstream level exceeded five outlet bounds with zero withdrawal. Initialization based on downstream setpoints eliminates these five overflows. However, the complementary XML check still detects 8,364,851.71 Pa at the outlet of closed regulator 2, against a service limit of 7,401,325 Pa. The retained reference case also satisfies the port bounds when the valves are closed.
- On `warm_2526`, configuration `d1` and `d1_2` leaves `sink_122` at 305 296.96 Pa below the minimum. The deficit reaches still 169 754.27 Pa on the official variant at 95 %. These tests do not conclude to impossibility.
- On `cold_3104`, `d1_3` closes valve 2. The branch from source 28 feeds regulator 6 with 222.019783 kg/s, while the branch from source 1 feeds regulator 1 with 113.984556 kg/s. Outlet 109 receives the flows from regulators 18 and 19, respectively 32.129513 and 89.682944 kg/s, the latter flowing through bypass. With 65 and 56 bar absolute at regulators 5 and 18, a deficit of 324,953.88 Pa remains at `innode_3`. The acceptance test uses 71.5 and 61 bar. Regulators 1 and 6 are widely open. Their setpoints of 86 and 81 bar are not reached. The downstream pressures of 62.11948 and 80.77940 bar correspond to the available pressures after losses. The [regulation model](../../../model/03-elements.md) describes this saturation.

### Coverage of the point

The calculation and replay are isothermal at 288.15 K using gas H, GERG-2008 direct, and Colebrook-White friction. The replay reassembles the equations from the commands and naming. It converges at the proposed point without correction, with an adimensional residual of 1.98 × 10⁻¹⁰ and a relative mass imbalance of 1.05 × 10⁻¹⁶. The thresholds remain 1 Pa, 10⁻⁶ kg/s, and 10⁻⁶ in relative terms for candidate comparison during replay. The three undefined circulation values of the ideal links 61, 71, and 73 are fixed at zero and reported.

| Check | Result |
| --- | --- |
| Replayed component | 568 nodes, 586 arcs, 159 boundaries, and 5,474 margins verified |
| Total delivered flow and fuel flow | 381,40867278 kg/s and 0 kg/s |
| Pressure at `sink_122` | 7,871,006.23 Pa absolute |
| Smallest named pressure margin | +31,325 Pa at `source_28`, anchor fixed at 8,390,000 Pa absolute |
| Maximum deviation from nominal flows and maximum nodal imbalance | 2.85 × 10⁻¹⁴ kg/s maximum for each |
| Analytical state completed | 582 nodes, 609 arcs, and 160 boundaries |

The [independent check](check-582.py) is derived from the XML. The six out-of-service islands contain 14 nodes, of which the only named boundary at `sink_21` is set to zero. The choice of 5 MPa absolute everywhere and zero flow within these islands constitutes an analytical solution. The eight internal links are `shortPipe` between nodes at the same elevation. The eleven valves and four remaining stations are closed or shut down according to published decisions. No dissipative conduits are omitted. The check rejects any other open link on these islands. It verifies node and arc limits, file direction in `.cdf`, pressures at closed ports, commands, nominal flows, and the balance of each node in the completed state. Five alterations on copies must be rejected.

**Nature of the proof.** The XML [GasLib](https://gaslib.zib.de/data.html) and the [network schema](https://gaslib.zib.de/schema/Gas.xsd) provide the inputs and constraints. The Python control is independent for balances and bounds. The conservation of mass law in pipes remains the same as in the solver during both calculations. The point demonstrates feasibility of a steady-state regime under these assumptions. It neither validates a measured trajectory, nor a compressed configuration, nor an economic optimum. The internal criterion for selecting an active station remains distinct. Credit is requested from the corpus authors, Pfetsch et al. (2012), [Validation of Nominations in Gas Network Optimization](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf), ZIB-Report 12-41, license [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/).

### Reproduction of the point

After compiling `nominated_study` as described below, from the root of the repository. The last file contains the two full fields and the explicit list of analytically computed nodes. Keep reports outside the repository.

```sh
out="$(mktemp -d)"
c07=docs/science/validation/nominations/c07
docker compose run --rm --no-deps -T -w /app back back/target/debug/examples/nominated_study \
  "$c07/cold-3104.json" --published-only --fixed-controls > "$out/cold-3104.json"
python3 "$c07/check-582.py" "$out/cold-3104.json" back/dat --full-state "$out/state.json"
```

SHA-256 fingerprints of the nomination, the converted network, the replay conditions, and the completed state on this run. The script also checks the fingerprints of the three network files mentioned above.

```text
73d1239cc789792e2f739667647d15a0c687c17a508977b1664b46cb45a9e1d6  nomination_cold_3104.scn
98763f0518c1b1f1d666df548c9b41f52e63910a04ca36db85f23b84ef24b322  network_sha256
f3a9c84276e1bac1ec85e4925b50721d8b2cfac4b5ded06a23a5ec276012f16c  boundaries_sha256
ec6f1e2d5740d4038874ab0c8adb586247627b8c719822a861a0ea1895c0d553  state.json
```

## Execution and licenses

The Rust service without mixed classification requires no Python packages or network access. The example `c07_ranked_choices` accepts a locally chosen adapter path selected by the operator. It uses `python3` and `timeout` GNU with a three-second limit per call. The process and its environment are under the operator's control. The Rust service launches no subprocesses and does not take any executable path during a study.

The benchmark used SciPy 1.17.1, NumPy 2.4.3, and HiGHS 1.12.0. HiGHS uses MIT and SciPy BSD 3-clause licenses. Redistribution conditions particularly include preservation of notices. The installed wheels include their own notices for linked libraries. GazFlow does not distribute these wheels. The optional nonlinear path used IPOPT Debian 3.11.9, whose package notably includes CPL 1.0. [HiGHS](https://github.com/ERGO-Code/HiGHS/blob/v1.12.0/LICENSE.txt) · [SciPy](https://github.com/scipy/scipy/blob/v1.17.1/LICENSE.txt) · [NumPy](https://github.com/numpy/numpy/blob/v2.4.3/LICENSE.txt) · [IPOPT Package](https://metadata.ftp-master.debian.org/changelogs/main/c/coinor-ipopt/coinor-ipopt_3.11.9-2.3_copyright)

## Reproduction

With the development image of the repository and the local public data expected by the [acceptance tests](../README.md), compile and execute the tests.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-study --no-default-features --test ranked_choices
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-study --features nlp-ipopt --test ranked_choices
docker compose run --rm --no-deps -T back cargo build --locked --offline \
  -p gazflow-study --no-default-features --example c07_ranked_choices
docker compose run --rm --no-deps -T back cargo build --locked --offline \
  -p gazflow-io --features nlp-ipopt --example nominated_study
```

In a Linux environment with compiled binaries, Python 3.12 and GNU `timeout`, from the root of the repository. The first call uses the local Python interpreter together with the two libraries mentioned above. The final call in the example selects a `PATH` where `python3` is missing SciPy and NumPy, to be adapted to the local installation. The verification script uses only the standard library.

```sh
out="$(mktemp -d)"
c07=docs/science/validation/nominations/c07
runner=back/target/debug/examples/c07_ranked_choices
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 \
  "$runner" scripts/nova/rank-c07.py > "$out/mixed.json"
"$runner" > "$out/reference.json"
PATH=/usr/bin:/bin "$runner" scripts/nova/rank-c07.py > "$out/unavailable.json"
for case in gaslib11-jour gaslib11-pointe gaslib40; do
  docker compose run --rm --no-deps -T -w /app back back/target/debug/examples/nominated_study \
    "docs/science/validation/nominations/$case.json" > "$out/$case.json"
done
docker compose run --rm --no-deps -T -w /app back back/target/debug/examples/nominated_study \
  docs/science/validation/nominations/gaslib582.json --published-only > "$out/gaslib582.json"
python3 "$c07/check.py" "$out" --journal "$out/mild-618-journal.csv"
```

To replay `cold_13`, copy the `gaslib582.json` recipe into the same directory and replace only the name `nomination_mild_618.scn` with `nomination_cold_13.scn`. For `warm_95_2051`, use the path `back/dat/Nominations-582_95-v2-20211129/nomination_warm_95_2051.scn`. The flag `--published-only` applies to both trials.
