# TRR154 GasLib-11, sinusoidal scenario

The TRR154 corpus provides boundary conditions over 24 hours and an initial state at t=0. The project page and the authors' GasLib-11 directory contain a single pair `.bcd` / `.state`. A comparison of calculated pressures or flows after t=0 requires another numerical reference using the same equations. [TRR154 Catalog](https://www.trr154.fau.de/transient-data/) · [Authors' GasLib-11 Directory](https://github.com/TRR154/InstationaryGasNetworks/tree/main/GasLib-11)

## Initial state and closures

Gabriel and Krug state in §2.2 that the initial state is computed using the steady-state ISO4 (1a) and (1b) equations. The mass flow rate is constant along each pipe. Pressure is discretized using implicit finite differences on a regular grid, with the friction and gravity terms evaluated at the downstream node of each spatial step. Optimization minimizes the sum of compressor pressure differences. The Darcy factor is `λ = [2 log₁₀(D/k) + 1,138]⁻²`. The equations involve the effective relation `ρ = p/c²` under constant wave speed. The file indicates `c = 340 m/s`, i.e., `c² = 115 600 m²/s²`. The report does not decompose this closure into composition, temperature, or compressibility parameters. [Gabriel and Krug, §2.2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf#page=7)

Figure 1 of the report shows an example of metadata `pipemodel=ISO2`. The FAU file used for this comparison omits this field. The [other distribution on GitHub](../b05/README.md) includes this metadata ISO2. Both sources are separately identified. The ISO4 reference above comes from the calculation method documented in §2.2. [Report, §1.1 and §2.2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf)

## Inventory for A-H3

| File | Content | XML Units | SHA-256 |
| --- | --- | --- | --- |
| `GasLib-11-sinus_5000_60-initial.state` | Pressures and flows at t=0 at nodes and on pipes, with spatial profiles. Pressure differences for the affected components. | `bar`, `kg_per_s`, `m`, `m_per_s` | `a4ca44941c0db7b9466c5745605f72b75b59559b2cf19c7c98153a46417cac07` |
| `GasLib-11-sinus-InputData.bcd` | Constant inlet pressures and sinusoidal mass withdrawals, sampled every 60 s from 0 to 86 400 s. | `bar`, `kg_per_s`, `s`, `m_per_s` | `309b61faf5cd3727448ad87549b0d38aa5cc629fff33d901f9b17daf01ba931e` |

`bar` is converted to absolute Pa for pressures and to Pa for pressure differences. The sign of boundary flows is positive at injection and negative at withdrawal. §2.1 explains that withdrawals were originally calculated from a volumetric nomination in GasLib and a normal density. `.bcd` already provides the mass flow rates to be used. [Gabriel and Krug, §1.1 to §2.2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf)

[`scripts/fetch_test_corpus.sh`](../../../../../scripts/fetch_test_corpus.sh) retrieves the two files under `docs/testing/corpus/external/transient/gaslib-11/`. The quantitative replay A-H3 at t=0 uses the same closures with stations cut at reconstructed suction pressures. The matrix compares against the analytical integral, and the FAU sheet separately preserves the descriptive deviation at outputs. The trajectory after t=0 remains to be qualified. [Scientific Historical Validation](../../../../archive/v1/validation.en.md)

## Reproduction of the initial case

After retrieving the corpus, the script recalculates the tree problem conditioned by the closure of V01 and the two active pressure minima. It requires the fingerprints of the three source files. The fingerprint of the `GasLib-11.net` network file is `80b97b511e67446d0c4c5a349177702bd1ad17986864b31434f8e2816752b2b4`. The authors' GitHub repository provides an alternative version of the initial scenario, which publishes different withdrawals. The version used here is the FAU pair from the table. [Validation case](../../cases/v4_trr154_gaslib11_initial/README.md)

```bash
scenario=docs/testing/corpus/external/transient/gaslib-11
output=docs/science/validation/cases/v4_trr154_gaslib11_initial
python3 docs/science/validation/transient/trr154_gaslib11/replay_initial.py \
  back/dat/GasLib-11.net \
  "$scenario/GasLib-11-sinus-InputData.bcd" \
  "$scenario/GasLib-11-sinus_5000_60-initial.state" "$output"
./scripts/validation.sh validation
```
