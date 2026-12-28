# B14 · synthetic reference cases of rapid maneuvers

This benchmark completes acceptance test F1 of B14. It verifies the transient engine behavior on geometries where assumptions, controls, and observables remain explicit. The independent closure of local laws and mesh comparison have distinct scopes.

## Test contract

**Active train.** A pressure-imposed supply, a station equipped with a piston and a fuel-powered engine, a pipe, and a pressure regulator discharging to a fixed-pressure outlet. A compression setpoint varies rapidly; when the calculated inlet pressure of the regulator drops below a programmed threshold, a new flow setpoint is triggered after an explicit delay. The compression command then raises the pressure. Compare calculated pressures, pipe and station flow rates, linepack, shaft power, fuel consumption, regulation mode, and triggering window. Independently verify the delay, consistency of commands before and after the action, mass conservation, inventory derived from cell integrals, and the ideal piston power law. Compare against refined trajectories for the coupled dynamics, for which no closed-form solution is assumed.

**Acoustic front.** The upstream pressure in a horizontal frictionless pipe rises slightly from equilibrium at rest, with the downstream end closed. Two pipe lengths give 20 and 24 cells of equal length, respectively, on opposite sides of the engine’s extended smoothing threshold. At a common distance, compare with the linearized characteristic solution before the first downstream reflection. For `χ = RT`, the linear perturbation satisfies `∂t p′ + (χ/A) ∂x q′ = 0` and `∂t q′ + A ∂x p′ = 0`. The incident wave has speed `√χ` and obeys `q′ = A p′/√χ`. The comparison starts with the 10 kPa jump at 1.25 s for the probe 500 m away and ends before the first reflection returns in the shorter pipe. Measure the half-height delay, the width between 10 and 90 % and excursions outside the ideal pressure range separately at accepted steps. The interpolated location lies between two observations and does not bound the continuous front.

**Pressure regulator C1 in ramp mode.** Reuse C1 and its schedule C5, the model, tolerances, and documented mesh elements. Check for the first stop if applicable, rejections, and coverage. Verify the two expected equilibria using the independent pressure-squared formula within the computed domain. No relaxation of control settings.

For the active train, vary the time step with fixed mesh, then vary the mesh with fixed time step, above the inverse Courant criterion of the box scheme. Publish the requested limits and the actually accepted time steps. A forced reduction due to a failure or a threshold search is distinct from a numerical rejection. Time-based comparisons use common windows and exclude interpolations that cross a control switch. For each threshold, separate the time of detection, bounds, delayed control, and unresolved intervals. The absence of a reference case does not establish compliance with continuous time limits.

The inventory is compared to `A∫p dx / χ` on the accepted pressure profiles. This check verifies consistency between inventory and exported field. It retains the same numerical density field and does not constitute a second pressure calculation. The signed balance additionally uses the stage flow integrals published by the solver. Without losses or recycling in the synthetic station, the shaft power is recomputed by `q_livré Cp T [(p_sortie/p_asp)^(R/Cp) − 1] / η`, then the fuel flow by `(100000 W + 2,5 P_arbre) / PCI`. The identity of `q_asp − q_livré = q_comb` is checked separately.

## Reproduction

Starting from the root of the depot, with the development image mounted as in Compose. No corpus download is used for these three reference cases. The JSONL file preserves accepted states even if integration stops. The Python verification uses the standard library.

```sh
out="$(mktemp -d)"
docker compose run --rm --no-deps -T back cargo run --locked --offline \
  -p gazflow-core --no-default-features --example b14_active_maneuvers > "$out/observations.jsonl"
python3 docs/science/validation/transient/b14/check_manoeuvres.py \
  "$out/observations.jsonl" > "$out/mesures.json"
```

`-- acoustic`, `-- c1`, or `-- active_dx125` can be added to the Rust command to isolate a set. The Python control requires the complete set.

## Results after correction of time step subdivision.

The [calibration of the last interval](calage-pas.md) enables the seven active configurations to reach 180 s and the two fronts to reach 6.25 s. The delayed control is detected in the seven calculations, with 28 kg/s after application. The default control rejects any truncated coverage in these nine cases. The option `--historical-prefixes` allows measuring the old prefixes for diagnostic purposes.

The maximum deviations below depend on the schedule described below. The absolute difference in application dates is given. Comparing with the finest grid simultaneously affects both the time step and the cell.

| Cell-by-cell and ceiling comparison | Surveys | Pressure (Pa) | Delivered flow (kg/s) | Inventory (kg) | Tree (kW) | Fuel (kg/s) | Dates |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 125 m, 4 and 2 s | 578 | 1 474 | 1.253 | 6.041 | 81.12 | 0.004056 | 0 |
| 125 m, 2 and 1 s | 595 | 1 192 | 1.126 | 4.260 | 72.90 | 0.003645 | 0 |
| 400 and 250 m, 4 s | 571 | 1 948 | 0.826 | 10.265 | 53.46 | 0.002673 | 0.441 |
| 250 and 125 m, 4 s | 565 | 1 101 | 1.886 | 12.774 | 122.11 | 0.006106 | 0.102 |
| 500 and 400 m, 4 s | 569 | 6 082 | 4.094 | 14.774 | 265.03 | 0.013252 | 0.645 |
| 125 m, 1 s and 62.5 m, 0.5 s | 600 | 2 037 | 1.089 | 10.540 | 70.49 | 0.003524 | 0.326 |

Maximums on a prefix may strongly underestimate those from the full maneuver. Between 2 and 1 s at 125 m, the pressure deviation increases from approximately 49 Pa to 1,192 Pa when including instants after the command. Spatial deviations in flow and power do not systematically decrease. Only the 62.5 m grid resolves the crossing at 0.4 s accuracy. The other six intervals remain flagged. The [regularity measurements](regularite.md) provide the new acoustic results and the five adaptive C1 tests.

## Historical results before correction

Measurements below obtained on `1cef8cf`. In the active train, the setpoint drops from 5.57 to 5.44 MPa absolute between 24 and 104 s, then to 5.56 MPa at 120 s. The regulator initially maintains 50 kg/s. A drop below 5.18 MPa brings the setpoint down to 28 kg/s after a 13 s delay. The rearm threshold is 5.50 MPa and the localization tolerance is 0.4 s.

| Cell and time step ceiling | Last accepted state (s) | Observations (s) | Hook width (s) | Observed application |
| --- | ---: | ---: | ---: | --- |
| 500 m, 4 s | 175.847099 | 100.407735 | 2.203868 | Yes |
| 400 m, 4 s | 180 | 99.763094 | 1.763094 | Yes |
| 250 m, 4 s | 180 | 100.203868 | 1.101934 | Yes |
| 125 m, 4 s | 180 | 100.101934 | 0.550967 | Yes |
| 125 m, 2 s | 180 | 100.101934 | 0.550967 | Yes |
| 125 m, 1 s | 112 | 100.101934 | 0.550967 | Absent from the prefix |
| 62.5 m, 0.5 s | 179.466937 | 99.775483 | 0.275483 | Yes |

The six hooks exceeding 0.4 s have an interval `time_tolerance`. The 62.5 m cell reduces the hook to 0.275483 s. At 125 m and 1 s, the planned action at 113.101934 s appears in the event log. It falls outside the coverage, which ends at 112 s. At 500 m and 62.5 m, the controller stops late before 180 s. The tracking log and prior states remain available.

The comparisons use a survey schedule of 0.25 s and only common time windows. Interpolations that cross programmed maneuvers, conditional maneuvers, or the interval between two different hourly maneuvers are excluded. The amplitudes below are maximum differences between calculations, without convergence order estimation. At 125 m and 1 s, the comparison stops before the delayed command. The 50 and 28 kg/s outlet flows are prescribed for this case. The flow rate compared in the table is that delivered by the station, measured at the inlet port of the pipe.

| Cell-by-cell and ceiling comparison | Surveys | Pressure (Pa) | Delivered flow (kg/s) | Inventory (kg) | Tree (kW) | Fuel (kg/s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 125 m, 4 and 2 s | 578 | 1 474 | 1.253 | 6.041 | 81.12 | 0.004056 |
| 125 m, 2 and 1 s | 352 | 49.01 | 0.044 | 0.354 | 2.88 | 0.000144 |
| 400 and 250 m, 4 s | 573 | 2 027 | 1.810 | 15.231 | 117.17 | 0.005858 |
| 250 and 125 m, 4 s | 565 | 1 101 | 1.886 | 12.774 | 122.11 | 0.006106 |
| 500 and 400 m, 4 s | 573 | 5 031 | 3.401 | 15.734 | 220.20 | 0.011010 |
| 125 m, 1 s and 62.5 m, 0.5 s | 353 | 25.55 | 0.012 | 0.098 | 0.81 | 0.000041 |

Between 400 and 125 m with fixed step size, the pressure difference decreases across successive comparisons, while the maximum power deviation increases slightly. From 500 to 400 m, the number of cells increases from 20 to 25 and the front smoothing threshold is exceeded. The acoustic marker isolates this change at a fixed cell length. On the active train, the fuel deviation relative to the independent law is at most `1,17 × 10⁻¹⁰ kg/s` and the mass residual of the stages at most `1,01 × 10⁻¹⁰ kg`. The independent quadrature of the net flow at accepted time instants, from 24 s to the last observation before the action, yields absolute inventory deviations of 0.347, 0.060, and 0.014 kg for step sizes of 4, 2, and 1 s at 125 m. This post-processing calculation uses a different quadrature than that of the stages.

### Acoustic front and C1

The front measurement is based on the prefix up to 5.5 s, before the first reflection returns at 6.414 s on the 20-cell pipe. Both calculations terminate after the analysis window and before the requested horizon of 6.25 s. The theoretical flow variation is 5.070 kg/s for the linearized step of 10 kPa. The flow results exhibit the same delays and spreads as displayed.

| Length, cell of 62.5 m | Last state (s) | Euler restart step | 50% delay (s) | Width 10–90% (s) | Pressure overshoot | Pressure precursor |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,250 m, 20 cells | 5.744233 | 1 | 0.048 | 0.502 | 10.26 % | 8.55 % |
| 1,500 m, 24 cells | 5.781250 | 5 | 0.094 | 1.336 | 0.46 % | 30.59 % |

The precursor is the maximum of the disturbance at the observed instants before the analytical arrival. Additional smoothing reduces overshoot in this case, with a broader and more advanced front of low amplitude. The mid-height arrival is delayed in both cases. The reference case uses a weak-amplitude wave and does not qualify industrial maneuvers.

C1 adaptive maintains by default the relative error of `10⁻⁴`, a maximum ratio of 2, and a ceiling of 60 s. At 500 m, the first trial stops at 0 s, with a normalized error of 1.455231 at the smallest allowable step of 0,645497870 s. At 250 m, the prefix reaches 3 600 s, then the normalized error is 1.165565 at the smallest allowable step of 0,322748935 s. At a prescribed step of 500 m, both stages at 7 200 and 14 400 s satisfy the pressure at 1 Pa and the historical flow criteria. The truncated coverage in adaptive does not allow confirming return to the initial operating regime.
