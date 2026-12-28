# R21 · Failure on a two-output search network

**With the same initial inventory, the branched side releases 108 g less in 449.36 ms** in the frictionless calculation at 512 cells per L. A short branch sends the wave earlier. The pressure rankings at both ends change during discharge. This result refers to a search geometry and an ideal gas. Nitrogen measurements cover only the straight tube during the first pass. The [rejection E06](../README.md) remains necessary.

[Pre-calculation protocol](protocole.en.md) · [Exploratory supplement](complement.en.md) · [Model and derivation](methode.md) · [Detailed results](resultats.json)

## When do the two discharges separate?

The network is at rest at 5.13 MPa absolute. The rupture creates two instantaneous full-section exits. Pipe G is straight with a closed bottom at L = 61.654 m. Pipe D splits at L/2 into two half-section branches. Their bottoms are located at 0.75 L and 1.25 L from the cut. Each side initially contains 4.92044 kg. The table refers to the frictionless case. Pressures are in MPa absolute.

| Time (ms) | G End | D End | Pressure Loss G (kg) | Pressure Loss D (kg) |
|---:|---:|---:|---:|---:|
| 112.34 | 1.432 | 1.432 | 1.0286 | 1.0286 |
| 224.68 | 1.432 | 1.432 | 2.0585 | 2.0585 |
| 235.91 | 1.432 | 1.396 | 2.1615 | 2.1609 |
| 269.62 | 1.432 | 1.171 | 2.4705 | 2.4403 |
| 314.55 | 1.369 | 1.019 | 2.8813 | 2.7651 |
| 359.49 | 0.944 | 0.941 | 3.2199 | 3.0617 |
| 404.42 | 0.686 | 0.827 | 3.4712 | 3.3368 |
| 449.36 | 0.520 | 0.614 | 3.6658 | 3.5581 |

![Simulated pressures at both ends from 11.23 to 449.36 ms](courbes.svg)

The first returns to the ends are expected at 233 ms on side D and 311 ms on side G, under the assumption of instantaneous transmission at the separator. At the end of the calculation, the cells adjacent to the bottoms of the short and long branches are at 0.530 and 1.176 MPa, respectively. If both branches have the same length L/2, the pressures recover those of the straight tube at each step on N = 128, to within 10⁻¹⁰ p₀.

## What does refinement verify?

N denotes the number of cells per L. The time step is halved with the cell width. Initially, the reference is the cell-integrated analytical expansion. After reflection at 449.36 ms, the hodograph solution is used only on the last three quarters of G. Across the entire network, successive grids are also compared at the same time. The last two columns compare N to 2N.

| N | Average error before reflection G and D (Pa) | Error on mass emitted per side (g) | After reflection G, hodograph (Pa) | Difference G (Pa) | Difference D (Pa) |
|---:|---:|---:|---:|---:|---:|
| 64 | 48 523 and 48 522 | 9.775 | 15 745 | 8 170 | 7 023 |
| 128 | 24 449 | 5.051 | 7 648 | 4 074 | 3 401 |
| 256 | 12 273 | 2.566 | 3 790 | 2 070 | 1 695 |
| 512 | 6 148 | 1.293 | 1 895 |  |  |

The latest pressure orders amount to 0.997 before reflection and 1.000 on the compared portion versus the hodograph. On successive meshes, they are 0.977 on side G and 1.005 on side D. The emitted mass before reflection, at 112.34 ms, converges with a final order of 0.989. Conversely, **the defect of the minimum pressure at the opening reaches 44.23 kPa on the four meshes**. This local startup defect persists, as in the [benchmark setup](../detente/amorcage/README.md).

## Friction sensitivity

The variant applies a constant Darcy factor of 0.010 from the [adiabatic wall benchmark](../detente/paroi/README.md). At 449.36 ms, the total emitted mass drops from **7.224 to 5.112 kg**. The pressure order at the lip reverses on the four meshes. Without friction, G is below D by 93.55 to 93.63 kPa. With friction, G is above D by 10.57 to 11.15 kPa. The comparison refers to this specific instant.

| Variant with N = 512 | Side | Loss (kg) | Remaining inventory (kg) | Energy emitted (kJ) | Pressure at the lip (MPa) |
|---|---|---:|---:|---:|---:|
| Without friction | G | 3.66582 | 1.25462 | 873.84 | 0.5201 |
| Without friction | D | 3.55810 | 1.36234 | 841.91 | 0.6137 |
| Darcy 0.010 | G | 2.58796 | 2.33248 | 647.86 | 0.5606 |
| Darcy 0.010 | D | 2.52378 | 2.39666 | 625.09 | 0.5500 |

With friction, the last pressure differences between meshes at 449.36 ms are 2,236 Pa on G and 2,193 Pa on D. The corresponding orders are 1.133 and 1.121. The wall exerts an impulse of +869.10 N·s on G and +882.00 N·s on D, to be added to the boundary impulses of −992.24 and −1,012.90 N·s. The model preserves total energy during this braking phase.

On the eleven trajectories, the maximum residuals at controlled instants remain below 1.14 × 10⁻¹³ kg, 3.98 × 10⁻¹⁰ N·s, and 5.15 × 10⁻⁹ J, with a maximal CFL of 0.340. The checker monitors each pipe segment, each joint, and each full side. Tests introduce errors that cancel out in the global balance. These checks do not validate the friction coefficient, the instantaneous opening, the mixing within the junction cell, or the absence of heat transfer.

## Comparison with initial nitrogen passes

On reuses the [archived delays 55](../detente/trajet/delais.json) on the frictionless pipe to the right with N = 1 024 and 2 048, starting from PT201, the pressure drops of 2, 5, 10, 15 and 20 bar, and the same stop at 169.999 ms on the measurement clock. Each simulated pressure is interpolated between centers and each passage between successive time instants. The [ranking E06](../detente/trajet/delais.py) preserves censored observations.

At both resolutions, **42 matched passages, 9 common absences, and 4 predictions of passage without observation within the window**. These four discrepancies pertain to PT213 and PT214 at 15 bar, PT212 and PT213 at 20 bar. The mean absolute error of the 42 matched delays increases from 1.994 to 2.015 ms. For the 55 bounded delays within the window, it increases from 4.187 to 4.200 ms. Refining the calculation does not resolve this discrepancy. This comparison reuses a known test without adjusting the model law. No sensor controls the pressures in the branched case.

Data derived from S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang, and S. W. Løvseth, [SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The [E06 processing](../detente/trajet/README.md) describes the clocks and the extraction of positions and first passages.

## Replay

Starting from the root of the deposit. The [Rust program](../../../../../../back/crates/gazflow-core/examples/rupture40.rs) is autonomous. The replay uses Rust 1.88 within the backend container. The [validator](verifier.py) employs the Python standard library and versioned references to E06. It checks balances and observed orders, then generates the JSON. The final digits may vary depending on the platform.

```sh
set -eu
d=docs/science/validation/transient/e06/rupture40
tmp=$(mktemp -d)
docker compose run --rm --no-deps -T back sh -ec '
  p=crates/gazflow-core/examples/rupture40.rs
  rustc --edition 2024 --test -O "$p" -o /tmp/tests
  /tmp/tests >&2
  rustc --edition 2024 -O "$p" -o /tmp/run
  /tmp/run
' > "$tmp/trace"
(cd "$d" && python3 -B -m unittest -v test_retour.py test_verifier.py)
python3 -B "$d/verifier.py" < "$tmp/trace" > "$tmp/rejeu.json"
cmp "$d/resultats.json" "$tmp/rejeu.json"
python3 -B "$d/courbes.py" | cmp "$d/courbes.svg" -
```

The JSON provides both sides in the order G, D. Intermediate pressures are taken at the midpoint between G and the trunk D. The last four cells correspond to G, the trunk D, the short branch, and the long branch. Boundary and braking impulses are added according to the [local sign conventions](methode.md). The curves at N = 512 contain 40 time instants spaced by L/(16c₀).
