# R09: select a steady-state service training with equal values.

## Criteria and references before execution.

The baseline case is the [reference C06](../c06/cas-r09.json) unchanged. Its SHA-256 value is `d4600137c1148a417739d0904ff824deffd7d17510ed5950ec95519edb99fcfe`. The load demand is 40 kg/s at node c. The inlet point is set to 3 MPa absolute, and the station targets 4.2 MPa at node b. The horizontal pipe from b to c has a length of 10 km and a diameter of 0.5 m. Both compression configurations use the same piston with efficiency 0.8. The replay limits C07 remain at 10⁻⁸ kg/s and 0.01 Pa, with a relative threshold of 10⁻⁶ between point and replay. The 60 kg/s from the linear ranking do not constitute a hydraulic envelope.

The test [gazflow-study](../../../../../back/crates/gazflow-study/examples/r09_station_cost.rs) reuses the constructor C07. It compares an exhaustive search `search_fixed_choices` against a second explicit path through available alternatives. The second path uses the same steady-state kernel and the nomination verifier. It provides access to rejected points and rejected bounds. The [Python arbiter](station_cost.py), independent of Rust and without external solver, enumerates file C06 and computes the following expectations. Both hydraulic paths use a total of 13 configurations. No classification weight is included in the controlled costs.

### Five original cases.

With two perfect electrical trainings and zero variable tariffs, the two fictitious fixed loads amount to 12 and 15 unit-hours. Both nominal points must be verified. The minimal cost is 12. Without the first machine, the cost must be 15. With a terminal minimum pressure of 4.3 MPa, both points are rejected. Without any machine, the domain is empty. If the first training is capped at 1 MW, its saturated point must lack pressure at delivery and the backup at 15 must gain.

The reference uses ideal methane at 288 K, cp = 2 200 J/(kg K) and R = 8,31446261815324 / 0,01604246 J/(kg K). With r = 4.2/3, the isentropic work is cp T (r^(R/cp) − 1). The shaft power thus amounts to 2 613 371.463 W. In saturation, this formula is inverted to 1 MW, yielding 3 423 048.743 Pa at the station outlet.

For each initial pressure b, the reader solves the Darcy pressure drop on a smooth pipe using dichotomy. For a test pressure c, the average pressure is 2 (b² + bc + c²) / (3 (b + c)). The average density follows the ideal gas law. Viscosity is based on Lee, Gonzalez and Eakin. The Colebrook equation is solved by fixed-point iteration in 1/√λ. The pressure drop b² − c² equals λ (L/D) (40/A)² RT for cross-sectional area A. The expected pressure c is 4 076 138.065 Pa, or 3 270 249.412 Pa under the 1 MW ceiling. The expected deficits are 223 861.935 Pa for the minimum recorded value and 629 750.588 Pa at the ceiling point.

### Three additional decisions on a derived benchmark

The control and base network are separately reloaded. The machine named `economique` receives a gas drive with the same mechanical ceiling, chemical input equal to twice the shaft power. The imposed PCI is 50 MJ/kg. The suction drawdown is 0,104534858529 kg/s. Delivering 40 kg/s thus requires 40,104534858529 kg/s at the source. Only the explicit convention `anchor_covers_fuel` permits this overreach in the source component. The backup remains electrical, with unit efficiency and a fictitious price of 0.05 unit per kWh.

| Derived case | Natural gas tariff per kWh PCI | Hourly gas cost | Hourly electricity cost | Expected choice |
| --- | ---: | ---: | ---: | --- |
| Source covering the fuel | 0.02 | 116.534859 | 145.668573 | Gas |
| Source covering the fuel | 0.03 | 168.802288 | 145.668573 | Electricity |
| Source fixed at 40 kg/s | 0.02 | Rejection of injection limit | 145.668573 | Electricity |

The fixed loads remain respectively 12 and 15. The tariff threshold is (3 + 0.05 P) / (2 P) = 0,0255739712 for P in kW. Compare the two prices only if both points ensure service. A rejected candidate receives no admissible cost. The arbiter requires all choices, their identifiers, the signs of the flows, and the reasons for rejections. It checks powers and costs at 10⁻⁸ relative accuracy, without relaxing pressure and flow requirements C07. Any unexamined choice, indeterminate point, or scenario permutation prohibits a verdict.

## Execution and reading of the choice

Starting from the root of the repository with the existing development image and the [CPU pilot](../../../../testing/cpu-budget.md), keep the two JSON files outside the repository. The example does not require IPOPT or a ranking adapter. The reader and its [counter-tests](test_station_cost.py) use the standard Python 3 library.

```sh
set -eu
out="$(mktemp -d)"
c07=docs/science/validation/nominations/c07
python3 -B -m unittest discover -s "$c07" -p test_station_cost.py -v
python3 -B scripts/cpu/budget.py -- cargo run --release --locked --offline \
  -p gazflow-study --no-default-features --example r09_station_cost > "$out/r09-cost.json"
python3 -B "$c07/station_cost.py" "$out/r09-cost.json" > "$out/r09-audit.json"
R09_COST_REPORT="$out/r09-cost.json" python3 -B -m unittest discover -s "$c07" -p test_station_cost.py -v
cat "$out/r09-audit.json"
```

In `decisions`, first read `supply_kg_s`, `delivery_kg_s` and `delivery_margin_pa` from each alternative. A positive pressure margin is insufficient if `refused` indicates an injection overrun. On verified points, `cost_per_hour` already includes `variable_per_hour`. `best` identifies the cheapest option. If it is zero, distinguish between an empty machine list and a rejected list of attempted commands.

The reader verifies the byte fingerprint of the input C06 and produces the fingerprint of the raw report. It retains the eight problem fingerprints computed by Rust, checks their format and uniqueness. It does not reconstruct the internal serialization of the engine. To control a replay, also compare the fingerprints and decisions against the files saved from the first execution. Mutation tests use synthetic points on the first call and engine outputs on the second. The second control reads and validates the original report before sorting machines by identifier to target mutations. The first 76 lines of this note form the preliminary protocol, SHA-256 `7000271c199c2436837258a1c3b546d20adf55f30b5308d20ac2168c9dc347a2`.

## Scope of the decision

- The [reference case C06](../c06/README.md) and the [results C07](README.md) distinguish the exhaustive minimum of 12 from the first backup point at 15 provided by a native budget limited to one rejection. The mixed ranking may alter the order. This control compares all available machines with fixed setpoints. It does not minimize continuous setpoints.
- The publicly documented nominations in C07 have their own assumptions. The verified points of GasLib-11 during daytime and peak demand consume respectively 0 and 0,4361111111 kg/s of fuel; those of GasLib-40 consume 0. They do not provide the fictitious tariffs of this benchmark.
- On [GasLib-582](README.md#verified-point-on-gaslib-582), `cold_3104` allows a checked point with fixed controls, five stopped stations, `dG_1=d1` and `dG_2=d1_3`. Among 76 combinations, 12 fail the component balance and 55 fail the capacity filter. Eight have not been hydraulically computed. The [XML check](check-582.py) focuses on balances and bounds. No optimal cost or economic bound is derived. The C07 searches on `mild_618`, `cold_13` and `warm_95_2051` remain without a verified point. They do not prove general impossibility.
- The [C09 allocation](../../transient/c09/README.md) values deliveries and linepack along a trajectory. Hourly loads from this steady-state comparison are not substituted. No site-level measurement is involved.

## Result of first pass

Execution in profile `release` without default features and independent reading satisfied the protocol. The eight cases total, across each of the two runs, 13 case-machine pairs, 9 checks, and 4 rejections. The empty case triggers no replay. The 26 reader mutations are rejected on synthetic points and on engine outputs.

The nominal recovers 12 and unavailability 15. Requirements at 4.3 MPa exclude both machines with a deficit of 223,861.935 Pa. The 1 MW ceiling excludes the first machine with a deficit of 629,750.588 Pa. Admissible points deliver all 40 kg/s at absolute pressure 4,076,138.065 Pa.

At the gas tariff of 0.02, gas training costs 116.534859 versus 145.668573 hourly units for electrical backup. At 0.03, gas costs 168.802288 and backup prevails. With fixed injection, the terminal margin remains positive at 176 138.065 Pa. However, exceeding the inlet nomination of 0,104534858529 kg/s still excludes the gas point even at the lower tariff. Electrical backup still ensures service.

SHA-256 fingerprints from the first pass; files preserved outside the repository.

```text
2a92b68996f9d78ab6792fa710f03b1955019aab645d4484c48acdd6781db4b8  r09-cost.json
83561b1a3a9c6894c3c07b6c5b14e7101f055aff8ae85b10bae713d5c456c0cb  r09-audit.json
```
