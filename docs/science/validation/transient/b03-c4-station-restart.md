# B03 · Restart after a C4 station switch

Case C4 uses the electric piston station from the [pilot components sheet](../../model/10-organes-pilotes.md#c4-station-setpoint-flow-rate-followed-by-maximum-pumping-existing-in-steady-state-to-be-proven). The mesh size of 250 m, the downstream pressure ramp from 40 to 43.5 bar, and the setpoints remain those of the initial test. The normalized error maintains its threshold of one.

Handling the slope breaks of B02 reduces the number of rejections of 50 to 18. Two arise from mode changes, sixteen come from returning to the adaptive regime after switches around 2 305 and 8 646 s. The time step TR-BDF2 immediately following the mode change starts with a duration of 150 s and normalized errors of 6.56 and 2.46 following the switch.

The first trial after the switch retains the step ratio rule. In case of rejection due to error, it is counted and the controller uses the pre-defined right to descend to the physical floor. It then proceeds with the [Euler restart filtered](b02-c5-pressure-slope.md#estimated-restart). In isothermal storage, both switches and the first two rejected trials result in four rejections. With default pipe storage and the [thermal relaxation](../../model/02-pipe.md#thermal-relaxation-storage) since December 25, 2026, the adaptive calculation counts eight rejections for the same steps; the four-rejection budget remains verified in isothermal storage (`c4_keeps_the_b03_budget_of_four_rejections_with_the_isothermal_storage`). Subsequent attempts remain subject to local thresholds. The 60 s imposed step reference case still counts four rejections and shows no reduction.

The steps verify pressure, flow rate, active equation, shaft power, and electrical power from the record. The circulation direction remains positive during both forward and return phases. Fuel is zero for this electric station. Control C9 separately checks the suction drawdown and mass balance of a gas engine station.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_station -- --nocapture

docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_station c4_measures_the_trajectory -- --ignored --nocapture
```

The diagnostic controller compares switch times and trajectories on two refinements, at 125 m / 1 s and 62.5 m / 0.5 s, with imposed steps. The discharge pressure, suction flow, and total inventory are compared at the time instances of the coarsest calculation, with linear temporal interpolation from the finest.

Values with default storage (thermal relaxation), recalculated on December 25, 2026; in parentheses, previously published values in isothermal storage.

| Computation | Forward switch (s) | Return switch (s) |
|---|---:|---:|
| Adaptive 250 m | 2 297.417 (2 305.004) | 8 638.682 (8 646.280) |
| Imposed 125 m / 1 s | 2 295.500 (2 295.500) | 8 631.500 (8 631.000) |
| Imposed 62.5 m / 0.5 s | 2 295.375 (2 295.388) | 8 631.250 (8 631.000) |

Compared with the finest run, the adaptive run detects the switches 2.04 and 7.43 s late (9.62 and 15.28 s with isothermal storage). Over the windows from 2 180 to 2 350 s and 8 500 to 8 790 s, the maximum differences are 43.20 Pa, 0.05061 kg/s and 0.9393 kg (665.33 Pa, 0.18921 kg/s and 5.4303 kg with isothermal storage). Between the two prescribed-step runs, the maxima are 0.1557 Pa, 0.000244 kg/s and 0.00413 kg (0.1270 Pa, 0.000283 kg/s and 0.00396 kg). The close agreement between the two prescribed-step runs indicates that the differences measured around the switches persist after both refinements. The comparison combines changes in mesh and time step. Reference case C4 validates the equilibria and the sequence of operating modes. Differences near the switches remain too large to validate maneuver times or instantaneous margins.
