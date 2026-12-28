# How far does expansion proceed in an isolated tube?

[Comparison with 16 sensors](mesures/README.md) · [Influence of friction and steel wall](paroi/README.md)

In the [ideal-nitrogen benchmark](azote.json), both fronts reach the closed ends at **179.74 ms**. They return to the opening edges at **310.60 ms**. By then the two openings have discharged **5.695 kg** out of the initial 9.841 kg. The calculation stops at the first return to an opening edge, even if an off-center opening leaves one side still partly at rest.

The [analytical benchmark](../../../../../../back/crates/gazflow-study/src/tube.rs) assumes a straight pipe with constant cross-section, closed at both ends prior to an instantaneous full-section cut. Both lips freely and independently discharge into the same back-pressure. The initially uniform and at-rest gas expands without friction or heat exchange. The wall is rigid. The model neglects the opening dynamics, external jets, branches, phase changes, and real-gas effects. **This mathematical benchmark qualifies no real rupture.** The [network driver rejection](../README.md) remains in force.

[Comparison with the sixteen sensors from test 11](mesures/protocole.en.md) separately studies the effect of reflection on pressure drops.

## Replay the benchmark

From the root of the depot, on an authorized local computing node.

```sh
docker compose run --rm --no-deps -T back sh -ec '
  cargo test --locked -p gazflow-study --lib tube::tests
  cargo run --locked -q -p gazflow-server --bin gazflow-back -- tube ../docs/science/validation/transient/e06/tube49/azote.json
'
```

The commands `gazflow-back tube fichier.json` and [`POST /api/v2/studies/tube`](../../../../../contracts/openapi-v2.yaml) accept the following seven fields only, without any additional field. The JSON body is limited to 16 Kio. In protected mode, use the authenticated service. All pressures are absolute.

| Field | Unit | Domain |
|---|---|---|
| `length_m` | m | Length L > 0 |
| `opening_m` | m | Abscissa b from the left end, 0 < b < L |
| `diameter_m` | m | Internal diameter D > 0 |
| `pressure_pa_abs` | Pa | Initial pressure p₀ > 0 |
| `temperature_k` | K | Initial temperature T₀ > 0 |
| `back_pressure_pa_abs` | Pa | Backpressure strictly between 0 and p₀ (5/6)⁷ |
| `sensors_m` | m | 1 to 8 distinct abscissas between 0 and L inclusive, except b |

Data must be finite. All computational scales (pressure, mass, time, flow rate, etc.) must remain representable in normalized double precision. These numerical checks do not verify the applicability of the ideal gas law to real nitrogen.

The `isolated_tube_first_return/v1` ratio provides 121 equally spaced samples, inclusive endpoints. The first sample represents the initial state. Pressures follow the sensor order. The instants `arrival_s` and `reflection_s` indicate the geometric passage of the direct and reflected fronts **at the sensor**, independently of display step size. Fundamentally, they coincide. On the long side, these timestamps may exceed `horizon_s`. They remain proper geometric markers for that side. No pressure or cumulative mass is extended beyond the common window. A continuous front does not yield a timestamp for crossing an instrumental threshold.

| Reference case abscissa (m) | Arrival (ms) | Return to sensor (ms) | Pressure at end of calculation (bar abs) |
|---:|---:|---:|---:|
| 0 | 179.74 | 179.74 | 15.7912 |
| 30.827 | 89.87 | 252.75 | 15.4180 |
| 77.0675 | 44.94 | 282.77 | 14.9559 |
| 123.308 | 179.74 | 179.74 | 15.7912 |

## From opening to first return

We set γ = 7/5 and R = 8,31446261815324 / 0,0280134 J/(kg·K). The initial wave speed is a₀ = √(γRT₀), the density ρ₀ = p₀/(RT₀), and the cross-section A = πD²/4. On each side of length ℓ, the local axis runs from the lip to the bottom. For a global abscissa q, we define X = |q − b|/ℓ and τ = t a₀/ℓ. The reduced wave speed c = a/a₀ is sufficient to compute p = p₀ c⁷ and ρ = ρ₀ c⁵.

- Until τ = X, the gas is at rest, c = 1.
- In [the initial range](../detente/amorcage/ideal.md), c = (5 + X/τ)/6. The reduced velocity is v = 5(c − 1). At the lip, v = −c and c = 5/6 as soon as opening occurs. Hence the sonic pressure p₀ (5/6)⁷, amounting to 14.3169 bar absolute on the reference case.
- The first reflected front follows dX/dτ = v − c starting from X = τ = 1. Its position is X = 6τ^(2/3) − 5τ. The function y²(6 − 5y) strictly decreases from 1 to 0 for y = τ^(1/3) between 1 and 6/5. Its inversion provides the sensor return time. At X = 0, we obtain τ = 216/125.

The common window ends at t = (216/125) min(b, L − b)/a₀. Until this time, the outlet flow rate from **each** opening remains equal to A ρ₀ a₀ (5/6)⁶, i.e. 9.16773 kg/s on the reference case. The initial mass is A L ρ₀. The field `discharged_mass_kg` accumulates twice the opening flow rate multiplied by the elapsed time.

## Celerity in the reflected zone

We restart [the hodograph of the right pipe](../rupture40/methode.md) with 0 ≤ s ≤ r ≤ 1/6, c = 1 − r − s and z = rs/c. The position primitive simplifies by setting d = r − s.

```text
τ = (1 + 6z + 6z²)/c³
X = 1 − d K                  K = 5τ − (1 + c + 2z)/c²
```

At fixed τ, a single unknown suffices. By setting u = τ c³, the positive or zero root is z = (u − 1)/(3 + √(3 + 6u)). We then substitute d² with (1 − c)² − 4cz and search for d² K² = (1 − X)² between the celerity at front τ^(−1/3) and 1. K is positive in the domain. The square computation allows maintaining the upper bound of 1 even if d² becomes negative once the bottom is passed.

Uniqueness is read from the characteristic relations of the hodograph. On a time-constant line, ds/dr = −τᵣ/τₛ with τₛ ≥ τᵣ > 0 for r ≥ s. Thus dc/dr = τᵣ/τₛ − 1 ≤ 0, strictly negative except at the bottom, and dX/dr = −2c τᵣ < 0. Celerity thus increases from the front toward the bottom. Each inversion uses 52 bisections over an interval of width at most 0.2. Effective accuracy remains limited by rounding errors in double-precision operations.

## Numerical checks

The Rust tests compare the reference case against the [primitive in r and s](../rupture40/retour.py) and verify three rational points of this solution, including the bottom. They also verify continuity with the return fan at the front, symmetry under tube inversion, dates outside the window, rejections, and the preservation of sensor ordering. A relative tolerance of 2 × 10⁻¹³ on reference values leaves room for rounding errors in power and inversion operations.

Another test reconstructs ρ = ρ₀ (p/p₀)^(5/7) from the pressure profile. It integrates Aρ using Simpson's rule, separating the zones upstream and downstream of the direct or reflected wavefront, with 128 panels per zone. At three cut-off abscissas and six time instances, it compares **on each side** the integrated inventory augmented by half the total rejection against the initial inventory on that side. The tolerated residual is 10⁻¹⁰ of the local initial inventory. This margin accounts for quadrature error. The mass of the profile and the flow rate at the outlet are computed separately. These checks verify the equations under the chosen assumptions. To assess their physical relevance, the [comparison with measurements](mesures/README.md) focuses on the pressure drops in the right half. The two-output calculation does not represent the actual mass rejected by a single-output device.
