# Sensitivity of service days of the 11th

The three [synthetic days](service11.md) satisfy the controls on the six grids. The 18 trajectories are reproduced in a second process. The largest pressure deviation at common instants between the two extreme grids reaches 13.43 Pa at `entry03`, ten minutes after peak onset. The smallest measured margin is 5,750 Pa on the variant with unavailability. Margins cover observed points, without guarantee between time steps or on another network.

## Decisions

The [protocol](protocole-maillage11.en.md) sets the mesh refinement and the [criteria B14](check_active_day.py) prior to computation. The signed balance is the cumulative sum of differences between inventory variation and net mass at boundaries. The absolute limit remains 10⁻⁷ kg. The [complete report](maillage11.json) provides command and trajectory fingerprints, the limiting constraint, and the date of each maximum deviation.

<!-- chiffres:maillage11 -->
| Day | Step (s) | Cells per pipe | Minimum margin (Pa) | Signed balance (kg) | Decision |
|---|---:|---:|---:|---:|---|
| Nominal | 300 | 28 | 13951.86 | +5.340e-08 | Accepted |
| Nominal | 150 | 28 | 13950.29 | +4.588e-09 | Accepted |
| Nominal | 75 | 28 | 13950.12 | +4.102e-08 | Accepted |
| Nominal | 150 | 56 | 13948.51 | +5.164e-09 | Accepted |
| Nominal | 75 | 56 | 13948.32 | +3.927e-08 | Accepted |
| Nominal | 75 | 112 | 13947.87 | +4.057e-08 | Accepted |
| Peak | 300 | 28 | 11110.60 | +6.973e-10 | Accepted |
| Peak | 150 | 28 | 11110.63 | +4.094e-09 | Accepted |
| Peak | 75 | 28 | 11105.36 | +7.319e-08 | Accepted |
| Peak | 150 | 56 | 11107.24 | +3.843e-09 | Accepted |
| Peak | 75 | 56 | 11101.98 | +7.407e-08 | Accepted |
| Peak | 75 | 112 | 11101.13 | +7.407e-08 | Accepted |
| Outage | 300 | 28 | 5750.00 | +1.614e-11 | Accepted |
| Outage | 150 | 28 | 5750.00 | +7.827e-08 | Accepted |
| Outage | 75 | 28 | 5750.00 | -3.274e-09 | Accepted |
| Outage | 150 | 56 | 5750.00 | +7.942e-08 | Accepted |
| Outage | 75 | 56 | 5750.00 | -4.188e-09 | Accepted |
| Outage | 75 | 112 | 5750.00 | -4.228e-09 | Accepted |
<!-- fin:maillage11 -->

## What changes with discretization

Maximum absolute deviations at 288 common instants between service computation (300 s, 28 cells per pipe) and the finest (75 s, 112 cells per pipe). Flow rate is that at each arc inlet, and fuel is that at each station. Both inventory indicators are computed separately.

<!-- chiffres:ecarts11 -->
| Day | Pressure (Pa) | Mass flow (kg/s) | Fuel (kg/s) | Linepack (kg) | Change since t = 0 (kg) |
|---|---:|---:|---:|---:|---:|
| Nominal | 3.761 | 0.0000458 | 6.97e-08 | 25.437 | 0.937 |
| Peak | 13.431 | 0.0318086 | 7.46e-06 | 27.378 | 2.878 |
| Outage | 5.780 | 0.0133949 | 1.32e-07 | 25.587 | 1.084 |
<!-- fin:ecarts11 -->

The initial inventory is recomputed with the discretized geometry. Its shift explains part of the inventory deviation on the day. During peak, the deviation on variation remains below 2.88 kg while the inventory deviation reaches 27.38 kg. None of these grid-to-grid deviations measures a mass leak in a trajectory.

The five differences decrease in each variant when the time step is refined to 28 cells and when the spatial discretization is refined to 75 s, respectively at the 288 and 1 152 common end steps. At peak time 75 s, the maximum pressure drops from 3.474 Pa over 28 to 56 cells to 0.869 Pa over 56 to 112 cells. The meshes share the same perfect gas and friction laws. These trends do not bound the error against reality and do not qualify other control sets for networks 11, 40, and 135.

## Replay

With the local corpus of [the acceptance test](journee.md), starting from the root, execute the [probe](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs) followed by the [comparator](maillage11.py). Both logs remain outside Git.

```sh
d=docs/science/validation/transient/b14
out="$(mktemp -d)"
for n in 1 2
do
  docker compose run --rm --no-deps -T back cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support::refine_service_days -- --ignored --exact --nocapture --test-threads=1 2> "$out/mesh$n.log"
done
python3 -B "$d/test_maillage11.py"
python3 -B "$d/maillage11.py" "$out/mesh1.log" "$out/mesh2.log" > "$out/verifie.json"
diff -u "$d/maillage11.json" "$out/verifie.json"
```
