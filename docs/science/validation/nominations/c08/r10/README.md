# R10 · What does the network of 3 + 5 kg/s deliver after a cut?

The [dimensioning C08](../README.md) requires 7 kg/s in year 5, i.e. 7.7 kg/s with reserve. This supplementary study directly requires 8 kg/s without reserve. It reuses the initial geometry, the two pressure minima, the relative step of 1/40 and the tolerances of C08. The data are synthetic. The [GasLib-11 projection](../README.md#public-data-projection) separately verifies a bound extraction on a serial corridor. The parallel network does not derive from this projection.

## Reproduce and interpret a result.

Start from the deposit root with Python 3.10 or later and the backend validation service. The [protocol](criteria.en.md) specifies the expected values prior to measurement. Begin by verifying the reference and the four existing tests, then export the studies into a new folder outside the deposit.

```bash
set -eu
d=docs/science/validation/nominations/c08/r10
OUT=$(mktemp -d)
printf '%s\n' "$OUT"
python3 -B "$d/../verifier-cas.py"
python3 -B "$d/reference.py"
python3 -B "$d/test_r10.py"
docker compose run --rm --no-deps -T back cargo test --locked --release \
    -p gazflow-study --test reinforcement -- --test-threads=1
for name in r10_export r10_precise
do
    run="$OUT/$name"
    mkdir "$run"
    rc=0
    docker compose run --rm --no-deps -T back cargo test --locked --release \
        -p gazflow-study --test reinforcement "$name" \
        -- --ignored --exact --nocapture --test-threads=1 \
        > "$run/r10.log" 2>&1 || rc=$?
    printf '%s\n' "$rc" > "$run/r10.status"
    verdict=0
    python3 -B "$d/verify.py" "$run" > "$run/r10.json" || verdict=$?
    printf '%s\n' "$verdict" > "$run/verification.status"
    test "$verdict" -ne 1 || exit 1
    python3 -B "$d/test_r10.py" "$run"
done
test "$(cat "$OUT/r10_precise/verification.status")" -eq 0
```

The first trial uses the solver's relative convergence of 10⁻⁸. The [counter-test](precision.en.md) applies 10⁻¹¹ to this single option. Each folder retains its own verdict, including if the second measurement passes.

The Rust test serializes the outputs of `reinforcement::compare`, including rejections. The [reader](verify.py) validates the fingerprints of the criteria and independent calculation, the exit code, and the four full studies. It returns 1 if the proof is invalid, 2 if a test pressure rejection deviates from the reference by more than 0.01 Pa, and 0 if the check is compliant. A non-compliance with code 2 preserves the measurements and deviations in the report. The values are validated independently of the chosen law. The three analytical checks start without logging. The fourth modifies in-memory copies of the measurements to test the reader.

In `r10.json`, select the law and the minimum pressure in `studies`. The three `cases` inputs cover the nominal, then the loss due to a and that due to b. Read `upper` for the graph cut, `verified` for the verified delivery on grid, `flows` for its distribution, and `unserved` for the unserved demand interval. `first_violations` provides the signed deviations of the first rejected trial, in Pa or kg/s depending on the unit. `preceding_exit_pa` preserves the pressure of the last rejection before the benchmark. The log contains the details of each trial.

## Result as of December 18, 2026

**Initial test not compliant with pressure threshold.** The Rust test completed and all four classical reinforcement tests passed. The reader retrieves twelve benchmarks and 217 physical rejections, including the expected double cause at 8 kg/s. Nevertheless, the pressures of twelve rejections exceed the tolerance of 0.01 Pa relative to the reference. All relate to the upper minimum. Under Colebrook-White, six occur without a and five without b. Under Nikuradse, one occurs without a. The maximum deviation reaches 0.023543 Pa at 1.35 kg/s under Colebrook-White without b. The reader code is 2. SHA-256 log of `c1a1ff86338786fe2dc6a57d9fd284baf35c8a7be44f3b5be6209feedcaad1f9`.

**Counter-test at 10⁻¹¹ compliant.** The [second resolution](precision.en.md) retrieves the twelve deliveries and the 217 rejections. The maximum deviation on pressures is 3.912 × 10⁻⁸ Pa, below the same 0.01 Pa threshold. Both readings pass four reader tests. This observation does not modify the default setting. The SHA-256 log of the second resolution is `63ea00486dcef211ad3f0d6502dc3e1e6724369f7beb2d9ba1e649e7a2866551`.

| Minimum output (absolute Pa) | Law | Nominal | Without a | Without b | Worst deficit at 8 kg/s |
| --- | --- | ---: | ---: | ---: | ---: |
| 4 800 000 | Colebrook-White | 7.8 | 5 | 3 | 5 |
| 4 800 000 | Nikuradse | 8 | 5 | 3 | 5 |
| 4 999 000 | Colebrook-White | 0.8 | 0.5 | 0.3 | from 5 to 7.7 |
| 4 999 000 | Nikuradse | 0.8 | 0.5 | 0.3 | from 5 to 7.7 |

The table gives the verified deliveries on grid in kg/s. In all cases, the cuts amount respectively to 8, 5 and 3 kg/s. Under Colebrook-White at 8 kg/s, the pressure of 4 910 941.12 Pa exceeds the lower bound. However, pipe b still exceeds its limit of 0,00117441 kg/s. A flow rate of 7.8 kg/s leaves a nominal deficit between zero and 0.2 kg/s. An exact split of 3 and 5 under Nikurad- se allows 8 kg/s at 4 911 152.73 Pa. These two results have distinct friction laws.

With the upper bound, each case retains 36 rejections before reaching its first verified delivery. The nominal deficit is then between zero and 7.2 kg/s. Without a, it lies between 3 and 7.5 kg/s. Without b, it lies between 5 and 7.7 kg/s. These wide intervals are explained by the relaxation of pressure constraints in the graph and by the grid step. The closed deficit of 4 kg/s from the initial C08 concerns a demand of 7 kg/s and another horizon.

## Independent calculation

The [reference](reference.py) inverts the isothermal pressure loss of a perfect gas in each horizontal pipe. It searches by dichotomy for the delivery pressure that yields the required flow. The solution of each branch is explicitly obtained for a given pressure. With `S = πD²/4`, `R = 8,31446261815324 / 0,01604246` J/(kg K), `λ` the Darcy factor, `ε` the roughness, and `μ` the dynamic viscosity,

```text
Y = q √λ = S √[(p₀² − p²) D / (L R T)]
q = −2 Y log₁₀[ε / (3,7 D) + 2,51 π D μ / (4 Y)]
```

The second equality eliminates the Colebrook-White Reynolds number. The Lee, Gonzalez and Eakin viscosity uses the density at the mean pressure `2(p₀ + p − p₀p/(p₀+p))/3`. For the Nikuradse law, the μ term disappears. Each controlled flow remains turbulent. The model and constants are common to both steady state and independent control calculations. The two solution methods differ. No field measurements are involved.

The rejections from the nomination verifier contain the pressures at boundaries and only violated margins. Each rejection pattern and its value are thus controlled. The full flows of branches are checked at verified points. The other branch flows from rejected tests remain predictions from the reference.

### Two manual verifications

For Colebrook-White, at 5 kg/s on branch b only, the reference gives 4,910,983.28 Pa at the outlet. At this same pressure, branch a would transport 2.998121 kg/s. The two parallel pipes would therefore deliver approximately 7.998121 kg/s at the ceiling of branch b. This point outside the mesh explains the gap between the graph ceiling and the best reference case on grid.

For the minimum pressure of 4,999,000 Pa, evaluating the formula of each branch at this pressure yields a total of 0.843359 kg/s under Colebrook-White and 0.852480 kg/s under Nikuradse. These analytical evaluations do not replace any bound from the report. To recover these bounds, launch from the root with the path variable defined above.

```bash
(cd "$d" && python3 -B - <<'PYTHON'
from reference import LAWS, flows, point, raw
pipes = raw["original"]
pb = point(5, LAWS[0], {"b":pipes["b"]})["p"]
print(pb, flows(pb, LAWS[0], pipes))
for law in LAWS:
    print(law, sum(flows(4999000, law, pipes).values()))
PYTHON
)
```

## Active variant

The [acceptance test C08 with station](../active/README.md) treats two alternative machines on a common pipe. It compares costs of two 100-hour blocks under nominal conditions. The ceilings of this study include an 8 kg/s limit on the gross inlet. The useful flow is reduced by the station's fuel consumption. The machines a and b in this case have no relation to the two independent pipelines studied here.

The SHA-256 report `e4b803fce8544ebf7a35d15059934557a5359498231fd0e0cd5d70353a2d1092` passes the [active check](../active/verify.py). The 55 studies and 74 commands yield a maximum deviation of 0.000246 Pa from the reference. In year 5, at a requested demand of 7 kg/s and 7.7 kg/s with reserve, machine b's loss leaves 6.54 kg/s verified with a diameter of 0.20 m. Increasing the diameter to 0.22 m results in 7.98 kg/s. The unserved flow, previously ranging between 0 and 0.46 kg/s on the initial mesh, is now zero. The nominal adjusted cost drops from 13,340.60 € to 12,533.40 € under the reference case assumptions. However, a cutoff of the inlet, pipe, or station eliminates all service in both variants. The worst deficit remains at 7 kg/s.
