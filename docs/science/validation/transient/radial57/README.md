# S4 · Heat conduction test after a 20 K step change

[Rust model](../../../model/radial57.md) · [Fixed protocol prior to calculation](protocole.md) · [Laboratory comparison on water](leeds.md)

The gas in a fictitious pipe changes from 285 to 305 K, with a constant far-field temperature of 285 K. The wall, coating, and ground are initially at 285 K. The [Rust test](../../../../../back/crates/gazflow-core/tests/radial_multilayer.rs) compares heat transfers against two distinct references.

## Analytical resistances and capacities

The sum of the exact cylindrical resistances, the two contacts, and the film gives 0,2284682673 m·K/W, corresponding to 87,5395093 W/m in steady state. The total capacity is 14 280 137 J/(m·K). Over four subdivisions, from 3 to 512 cells, the test requires a relative error below 5 × 10⁻¹⁴ for resistance and the three material capacities. It verifies uniform rest without drift, steady-state regimes of opposite signs, and transfer symmetry with finite gas capacity. A restart following a change in both boundaries must recover the same state and the same balance as continuation. Any additional contact, a different mesh even at constant size, a truncated profile, or a profile exceeding the budget is rejected.

## Independent transient reference

The [Python calculation](reference.py) works on the continuous equation, without finite volumes, operates in time, and does not include the Rust kernel. Let $\theta$ be the deviation from the initial temperature and $q$ be the heat flux per meter, positive outward. In the Laplace domain, with variable $s$,

$$ \frac{d\widehat\theta}{dr}=-\frac{\widehat q}{2\pi r k}, \qquad \frac{d\widehat q}{dr}=-s 2\pi r c \widehat\theta . $$

The calculation imposes a zero temperature gradient and a provisional unit flow at the outer radius. It integrates toward the pipe using a fourth-order Runge-Kutta method, adds the temperature jump due to flow at each contact, and then accounts for film drop. By dividing the two boundary flows by the resulting gas temperature, the responses per unit solicitation are obtained. Multiplication by $20/s$ yields the step, and a further division by $s$ gives the accumulated energies. Inversion follows Talbot's contour $s=(0{,}4 N/t)\alpha(\cot\alpha+i)$, with $N=24$ points on the upper half and conjugate symmetry. The calculation also checks the inversion of known steps and ramps. At zero frequency, it compares the two flows against the exact steady-state resistance.

Each layer of thickness $e$ uses $32\max(16,\lceil e\sqrt{|s|c/k}\rceil)$ intervals. By separately reducing the multiplier to 16 and the contour point count to 20, the largest observed differences are 2.69 × 10⁻⁶ W/m and 3.82 × 10⁻¹⁰ of the input energy at the same date. These differences evaluate the numerical sensitivity of the benchmark. Values at distant locations at 1 h are negligible at this control resolution.

| Date | Gas in W/m | Distant field in W/m | Accumulated gas in MJ/m | Accumulated distant field in MJ/m |
| --- | ---: | ---: | ---: | ---: |
| 1 h | 237.349408 | ≈ 0 | 0.935964 | ≈ 0 |
| 1 j | 136.579116 | 0.743030 | 14.473712 | 0.008626 |
| 7 j | 93.118737 | 71.173435 | 69.351465 | 21.023012 |
| 30 j | 87.542696 | 87.530156 | 244.793441 | 190.627522 |

## Observed differences on December 26, 2026

The six Rust tests pass. The model reduced to 18 cells and the one with 144 cells meet their respective targets of 3% and 0.5% on the **input scales** of this case. The minimal mesh with one cell per material preserves resistances and capacities, but its error reaches 23.56% at day 7. This three-material benchmark is distinct from the historical network model with two capacities.

For each date, the table provides the maximum of four absolute differences, in percentage. The two powers are referenced to the gas-side reference power. The two accumulated energies are referenced to the reference input energy. The base step successively takes values of 30, 300, 1,800, and 3,600 s over the intervals ending at the four dates. The "Divider" column applies to these four steps.

| Wall / coating / floor | Divider | 1 h | 1 j | 7 j | 30 j |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 / 1 / 1 | 4 | 18.76023 | 18.15775 | 23.55779 | 10.57204 |
| 1 / 1 / 16 | 4 | 0.36987 | 0.10241 | 0.24656 | 0.06717 |
| 2 / 2 / 32 | 4 | 0.10235 | 0.02932 | 0.08335 | 0.01681 |
| 4 / 4 / 64 | 4 | 0.03438 | 0.01245 | 0.04294 | 0.00419 |
| 8 / 8 / 128 | 4 | 0.01732 | 0.01092 | 0.03286 | 0.00104 |
| 8 / 8 / 128 | 2 | 0.02893 | 0.02134 | 0.06234 | 0.00102 |
| 8 / 8 / 128 | 1 | 0.05213 | 0.04217 | 0.12124 | 0.00099 |

On the finest grid, the worst of the four date differences decreases with each halving of the step. At 30 days, it increases slightly. A single instant may mask the compensation between time and spatial errors.

By directly comparing the two meshes at a quarter time step, the signed differences are obtained, reduced model minus full model.

| Date | Gas in W/m | Distant field in W/m | Cumulated gas energy in kJ/m. | Cumulated distant field energy in kJ/m. |
| --- | ---: | ---: | ---: | ---: |
| 1 h | −0.80346 | ≈ 0 | −3.300 | ≈ 0 |
| 1 j | +0.04389 | +0.13141 | −5.242 | +2.766 |
| 7 j | +0.03478 | −0.19899 | +13.904 | −88.779 |
| 30 j | +0.00013 | −0.00044 | +29.852 | −161.897 |

**The choice of denominator depends on the distant boundary.** At day 1, this boundary received only 8,625.54 J/m out of 14.47 MJ/m entering. The reduced model gives 11,587.38 J/m and the full model 8,821.28 J/m. Normalized by the energy received at this boundary, the differences reach 34.34% and 2.27%, respectively. For instantaneous power, the corresponding differences are 18.82% and 1.14%. Thus, satisfying the above targets does not guarantee uniform relative accuracy in distant exchanges.

At each time step, the difference between heat entering and leaving by material is compared to the solver's inventory variation and to the one recalculated from preserved temperatures. On steps and sensitivities, the largest discrepancy is 4.031 × 10⁻⁷ J/m, below 10⁻⁵ J/m. At all four time points, the integral of energy entering minus leaving and the total inventory recalculated from the start differ by less than 10⁻³ J/m.

## Sensitivity of exchanges

Variation of power delivered by gas, in W/m, relative to the 8/8/128 calculation at a quarter time step. Each line modifies only one parameter or both contacts simultaneously. The amplitudes are illustrative.

| Variation | 1 h | 1 j | 7 j | 30 j |
| --- | ---: | ---: | ---: | ---: |
| Film −20 % | −38.578 | −12.998 | −6.281 | −5.922 |
| Film +20 % | +35.007 | +10.052 | +4.668 | +4.450 |
| Soil conductivity −20 % | −2.740 | −9.955 | −10.720 | −12.677 |
| Soil conductivity +20 % | +2.174 | +8.195 | +9.647 | +11.152 |
| Contact resistances −20 % | +0.694 | +0.349 | +0.164 | +0.155 |
| Contact resistances +20 % | −0.686 | −0.347 | −0.164 | −0.155 |

The film dominates at 1 h, soil conductivity at 30 d. For comparison, the absolute power discrepancy between the reduced model and the reference at the gas side is 0.790 W/m at 1 h and 0.00018 W/m at 30 d. These sensitivities pertain to the properties selected for the test, without any probability law or on-site calibration.

## Reproduce

From the root. Python 3.10 or later, standard library. Without arguments, the script recalculates and verifies the [reference case](reference.json). Only `--write` replaces it. Core tests directly use the recorded reference case and require no external data.

```sh
python3 docs/science/validation/transient/radial57/reference.py
docker compose run --rm --no-deps -T back cargo test --locked --profile validation -p gazflow-core \
  --test radial_multilayer -- --nocapture --test-threads=1
```
