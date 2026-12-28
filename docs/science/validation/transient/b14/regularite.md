# C1 adaptive and smoothing of short pipes

The acceptance rule and numerical restart are preserved. A rejection of an adaptive step now indicates the actually attempted scheme, filtered restart if applicable, the requested minimum, the next calendar cut, and the cell determining the Courant inverse floor of the stage. This information accompanies the last accepted state.

## Observed domain of case C1

The [reference case C1](manoeuvres.md) retains its schedule, relative tolerance `10⁻⁴`, solver absolute floors, minimum study value 0.1 s, maximum value 60 s, and time step ratio 2. The regulator maintains high-flow mode at a flow rate limit of 50 kg/s and low-flow mode at an upstream pressure minimum of 5 MPa absolute. The stage reference uses `p_amont² − p_aval² = K q²` in the pipe. Historical criteria are 1 Pa on pressure, `10⁻⁸` relative on pressure-limited flow, and `10⁻⁹ kg/s` on capped flow.

| Cell (m) | Covered time (s) | Accepted steps | Minimum acceptable at rejection (s) | Normalized error at rejection |
| ---: | ---: | ---: | ---: | ---: |
| 500 | 0 | 0 | 0.645497870 | 1.455231 |
| 400 | 0 | 0 | 0.516398296 | 1.213192 |
| 250 | 3 600 | 114 | 0.322748935 | 1.165565 |
| 200 | 14 400 | 401 | | |
| 125 | 14 400 | 392 | | |

At 200 and 125 m, the calculated pressure levels differ from the reference by less than 0.000017 Pa and their flow rates by less than `3,5 × 10⁻¹⁰ kg/s`. This domain covers two meshes validated for this profile. The rejections describe the controller and the tested boundaries.

To examine the first rejection at 500 m, an imposed Euler step executes only the first interval of 0.645498 s. Two calculations at 62.5 and 31.25 m, using TR-BDF2 with two and four steps, cover the same interval above their floors. At 500 m, the first Euler state differs from the finest by 0.002495 kg/s on the average of the flow rates at the two faces of the first cell. The refined references differ by 0,0000028 kg/s on this observable. At 500 m from the inlet, the pressure deviation of the first Euler is 5.414 Pa. The inlet flow rate varies by −0.06988 kg/s on the fine mesh. The linearized wave impedance without friction gives −0.07272 kg/s at this instant and provides the scale of the excitation. The local comparison uses a mixed space-time reference. It shows here a margin on an observable, while the adaptive control normalizes the maximum over all differential variables. It neither justifies replacing the estimator with this measure nor extending the validated domain to the entire horizon on the coarse mesh.

## Reference waves of 19 to 25 cells

The benchmark maintains a mesh of 62.5 m, a pressure step of 10 kPa at 1.25 s, and a sensor at 500 m. It compares the prefix up to 5.5 s, before the first reflection from the shortest pipe. The characteristic model uses `w± = p′ ± √χ q′/A`, with two propagation directions. The oracle solves the scalar recurrence box in each characteristic direction. Two equations determine the incoming characteristics by imposing pressure at the left and zero flow at the right. The oracle knows only the exit times and the integrators actually used by GazFlow, then recalculates the fields. Control is applied to the sensor pressures and flows, with criteria of 0.01 Pa and `10⁻⁵ kg/s`.

The delay is the difference between the interpolated passage at mid-height and the arrival of a characteristic at 500 m. The width is the interpolated duration between 10 and 90%. The precursor is the maximum observed before this arrival, normalized to the step. These measures separately inform the overshoot, spread, and phase.

| Cells | Euler restart step | Overshoot | Delay (s) | Width (s) | Precursor |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 19 | 1 | 10.26 % | 0.048 | 0.502 | 8.55 % |
| 20 | 1 | 10.26 % | 0.048 | 0.502 | 8.55 % |
| 21 | 4 | 2.63 % | 0.090 | 1.255 | 30.59 % |
| 22 | 4 | 1.18 % | 0.090 | 1.255 | 30.59 % |
| 23 | 5 | 0.85 % | 0.094 | 1.336 | 30.59 % |
| 24 | 5 | 0.40 % | 0.094 | 1.336 | 30.59 % |
| 25 | 5 | 0.40 % | 0.094 | 1.336 | 30.59 % |

The oracle also compares one to six recovery intervals, the first always using Euler. For the subsequent intervals, three options are examined: a full Euler step, a pair of admissible half-steps Euler, and a centered θ step. For the Courant scalar box `C`, positivity of coefficients requires `θC ≥ 1/2` and `(1−θ)C ≤ 1/2`. The θ step takes the smallest value compatible with these two constraints. At the Euler floor `C ≈ 1/2`, they impose `θ ≈ 1`. This property of the frozen scalar problem does not by itself guarantee stability for an active network.

On 20 cells, a pair of half-Euler steps at the second interval reduces the overshoot to 3.91% and the delay to 0.040 s, with a width extended to 0.702 s. A θ step at the second interval yields an overshoot of 4.32%, a delay of 0.062 s, and a width of 0.668 s. With 24 cells, four pairs after the first Euler give an overshoot of 0.21%, a delay of 0.040 s, and a width of 1.069 s. This last improvement concerns a fixed schedule and a linear equation. The variants tested for 20 cells do not eliminate the trade-off between overshoot and spread. The current smoothing rule is retained. The oracle quantifies its domain and provides a reference for a future method without transferring this qualification to the nonlinear system.

## Reproduction

```sh
out="$(mktemp -d)"
for case in c1-local c1-domain front-domain; do
  docker compose run --rm --no-deps -T back cargo run --locked --offline \
    -p gazflow-core --no-default-features --example b14_active_maneuvers -- "$case" \
    > "$out/$case.jsonl"
done
PYTHONDONTWRITEBYTECODE=1 python3 docs/science/validation/transient/b14/check_regularity.py \
  "$out/front-domain.jsonl" "$out/c1-local.jsonl" "$out/c1-domain.jsonl" > "$out/regularite.json"
```
