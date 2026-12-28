# C08 Capacity, N-1, and reinforcement

`gazflow_study::reinforcement::compare` compares pipe variants across multiple time horizons with a single inlet and a single outlet. The function uses the existing steady-state model and nomination checker. It operates without IPOPT.

## Bounds, service, and cost

The graph calculation uses signed mass bounds from pipes and inlet and outlet capacities. The absence of a flow bound leaves the corresponding direction unbounded in this relaxation. A finite cut publishes the works and bounds that constitute the bottleneck. The graph relaxes pressure equations, friction equations, and mandatory minimum flow constraints.

For each time horizon and each variant, the service evaluates the nominal value followed by each individual pipe loss selected. Unavailability refers to physical removal of a component. Pressure bounds at nodes, the reference point, gases, and pipe pressure limits remain unchanged. Idle islands are not included in the hydraulic replay. Pipes designated for N-1 remain identified across variants.

The reserve margin uses the requested flow from `D` multiplied by `1 + fraction_de_réserve`. The replay attempts the minimum between this flow and the graph bound, then performs a decreasing mesh of positive flows with an explicit budget. A service evaluation is only qualified after replay and pressure and flow checks. The verified best delivery provides a lower bound on capacity. A numerical or physical rejection on a control does not tighten the upper bound and does not prove flow impossibility.

Unserved demand appears as an interval. Its lower bound equals `max(0, D - borne_de_graphe)` and its upper bound equals `max(0, D - livraison_vérifiée)`. In the absence of a successful replay, the upper bound is `D`. The lower bound is zero when the graph provides no upper bound. The worst N-1 interval takes the maximum over each end for selected contingencies and the nominal value. Reserve margins remain published per case.

Costs are withdrawals in EUR explicitly entered for each scenario. A reinforcement takes effect at the horizon reaching its commissioning year. Its investment and each operating cost are discounted according to `coût / (1 + taux)^année`. The comparison presents cost and service separately on the same horizons. No failure price or value per unserved kilogram is assumed.

## Analytical reference and replay

Two parallel pipes have capacity limits of 3 and 5 kg/s. Reinforcement increases the first to 6 kg/s. The graph values follow the sum of nominal flows and the remaining flow after removing one pipe. The [fixed reference fig](cas-r10.json) specifies geometry, pressures, and calculated results prior to replay. Its Python verification uses parallel sum and update, independently of Rust. It also checks the order of magnitude of pressure losses using the isothermal ideal gas equation and a Darcy factor of 0.04.

| Variant | Nominal | Without a | Without b | Unserved demand closes after 5 years | Cost in year 0 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Initial | 8 kg/s | 5 kg/s | 3 kg/s | 4 kg/s | 54.84 € |
| Reinforced | 11 kg/s | 5 kg/s | 6 kg/s | 2 kg/s | 105.75 € |

The [R10 route at 8 kg/s](r10/README.md) separately tests the three initial cuts, retains rejections, and measures the effect of pressure and hydraulic split between branches.

The nominal and N-1 columns publish the graph capacities. The replay of year 5 targets 7.7 kg/s in nominal with reserve, followed by remaining flows when a pipe is removed. The requested flow without reserve amounts to 6 kg/s in year 0 and 7 kg/s in year 5. The calculations maintain an inlet pressure of 5 MPa absolute, a minimum delivery pressure of 4.8 MPa absolute, and a maximum pressure of 5.5 MPa absolute per pipe. A first exploratory trial with pipes four times longer verified only 5.775 kg/s on the nominal mesh. The reference case fixed lengths were then selected using the isothermal geometry control. The pressure thresholds and mass ceilings announced for each variant have been preserved since the exploratory trial. The counter-reference case fixed the outlet limit at 4 999 000 Pa absolute to highlight the difference between the graph and the replay with constrained pressure.

References use synthetic calculations and assumptions. The service covers simple pipe losses on passive networks with a single inlet and outlet. Scenarios involving a station, pilot valve, multi-output allocations, failure probabilities, and measured pressure remain outside the scope of `reinforcement::compare`. A [separate active reference](active/README.md) examines a station with two configurations, fuel, simple cuts, and a diameter change with updated cost. The passive inlet point remains unchanged.

## Public data projection

The derived file [link](gaslib11-bornes.json) provides the identified topology and injection and transit boundaries derived from the GasLib-11 delivery issued in November 30, 2021. The three sources declare a normal volumetric density of 0.785 kg/m³. Each normal flow boundary in thousands of m³ per hour is converted by `1 000 × 0,785 / 3 600`. Positive withdrawal values at outlets become negative injections. The two directions of arcs retain the document's orientation. [GasLib Data](https://gaslib.zib.de/data.html) · [Connection Schema](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=74) · [GasLib Publication](https://doi.org/10.3390/data2040040)

The published network is attributed to the GasLib consortium of the BMWi 0328006 project and is provided under a CC BY 3.0 license. Its header requires citation of Pfetsch et al., ZIB Report 12-41. The derived file preserves the SHA-256 fingerprint of the document and the transformed flow data. [ZIB Report 12-41](https://optimization-online.org/2012/11/3694/) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

For the projection, only the passive corridor `entry02, N03, N04, N02, exit01` is retained. `pipe05_N02_N04` is thus traversed in reverse direction. The graph mass capacity is 109,0277778 kg/s, limited by `entry02`, and drops to 0 kg/s after the failure of any one of the four pipes in this isolated corridor. This choice omits alternative routes, stations, and other network nominations. The public dataset qualifies extraction and cuts, and the synthetic reference case validates replay under the stated limits. The hydraulic point GazFlow-582 on a published nomination remains open in the [check C07](../c07/README.md).

## Execution

```sh
c08=docs/science/validation/nominations/c08
python3 "$c08/verifier-cas.py"
python3 "$c08/extraire-bornes.py" back/dat/GasLib-11-v1-20211130.net \
  --check "$c08/gaslib11-bornes.json"
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -j 3 -p gazflow-study --test reinforcement
```
