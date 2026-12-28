# Synthetic benchmarks L6

The ideal gas reference has `Rₛ=500 J/(kg·K)`, `T=300 K`, and an isothermal sound speed `c=√(Rₛ T)`. A steady-state wave in a horizontal 1 000 m pipe with no friction has a fixed pressure at one end and zero flow at the other. Its period is `4 L/c`, and the pressure at the closed end is evaluated after one-eighth of this period. The initial perturbation has an amplitude of 1 000 Pa. [Rust Oracles](../../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

| Method | Pressure error, 8 time steps | 16 time steps | 32 time steps |
|---|---:|---:|---:|
| Euler implicit | 24.916349 Pa | 13.051768 Pa | 6.674638 Pa |
| TR-BDF2 | 0.209876 Pa | 0.049410 Pa | 0.009111 Pa |

The temporal estimation uses the same mesh of 160 cells. A second calculation isolates the spatial truncation error by enforcing exactly the manufactured wave's temporal derivative. As the solution passes the inverse Courant floor, the characteristic mode of the box alternates sign in the local oracle. The network solver rejects a time step of 0.2 s when the bound is 0,322748612 s. [Network Sentinels](../../../../back/crates/gazflow-core/tests/transient_network.rs)

## Dynamic scale verification near zero flow

On the Euler steps of the wave above, the largest raw defect ratio relative to the sum of the inventory variation modulus and inlet flow rates reaches `1,394176e−10`. Step 2 out of 32 at cell 160 exhibits this ratio with `Δt=0,040343576522993925 s`, a length of 6.25 m, and the two inlet flows in the signed identity `−0,0006246939756218829` and `0` kg/s. The defect in double precision from pressure difference is `1,74186620e−13 kg/s`.

| Entry of recalculation | Upstream port | Downstream port |
|---|---:|---:|
| Previous pressure, Pa abs | 3 000 999.3497982393 | 3 000 999.397960267 |
| Current pressure, Pa abs | 3 000 998.146501789 | 3 000 998.194605826 |
| Previous density stored, kg/m³ | 20.006662331988263 | 20.006662653068446 |
| Current flow rate, kg/s | −0.0006246939756218829 | 0 |

The diameter is 0.8 m and `Rₛ T=150 000 J/kg`. The rounding margin of eight times `ε × échelle de stock` is `5,53490591618e−12 kg/s` in this cell. A sentinel separately injects a flow error of `1e−9 kg/s` at the upstream side of a short cell. The only inventory norm would drop below `1e−12`. The dynamic criterion rejects the state and names the continuity equation. [Rejection Sentinel](../../../../back/crates/gazflow-core/src/assembly/system/tests.rs)

The test prints a JSON object with pressures at two timestamps and stored densities. A recalculation with 70 decimal digits and exact binary values of this object yields `1,74186677098450e−13 kg/s` with `Δp/(Rₛ T)` and `1,70099587285614e−13 kg/s` with `p^{n+1}/(Rₛ T) − ρⁿ`. The comparison preserves the sign, unit, and dynamic scale. The absolute defect of the global balance is controlled at `1e−8 kg` at each reference case step.

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_acoustics -- --nocapture > /tmp/onde-l6.log
sed -n 's/^Worst Euler density-difference witness //p' /tmp/onde-l6.log
```

In a decimal calculation, convert each binary number using `Decimal.from_float`. Multiply the sum of the two density differences by `π D² L/(8 Δt)`, then add the downstream flow rate and subtract the upstream flow rate. For the pressure-based formula, compute each pressure difference before dividing by `Rₛ T`.

## Propagation, period, and rapid closure

For a frictionless wave with 100 cells and 80 time steps per period, the measured period between two descending passages is 10,33032146 s with TR-BDF2 and 10,34900177 s with Euler, for an analytical value of 10,32795559 s. After one analytical period, the ratio between numerical amplitude and initial perturbation is 0.999988 with TR-BDF2 and 0.781865 with Euler. [Oscillation test](../../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

The instantaneous closure of the downstream port of a frictionless pipe initially operating at 2 kg/s induces a superpressure of `c Δṁ / A`, i.e., 1 541.011110 Pa. At half the transit time, the Euler restart followed by TR-BDF2 calculation yields 1 541.011110 Pa at the closed port. At the upstream port, the time when the flow rate reaches the midpoint between the two plateaus is 2,59895722 s, with an analytical value of 2,58198890 s. The time step is 0,03797043 s and the cell length is 8.33 m. The error of 0.01697 s is below the transit time of a cell, 0.02152 s. [Closure test](../../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

## Schedule and inversion

A ramp withdrawal from 2 to 8 kg/s over 20 s results in five rejected trials. The accepted time steps successively measure 20, 6.0214, 6.2737, 8.5818, and 19.1230 s. The normalized differential error remains at most equal to one with a relative tolerance of 0.005, two absolute tolerances of 1e−6 in SI units, and a maximum time step ratio of four.

On a two-pressure loop, a suction operation transformed into reverse injection reverses the flow rate in a pipe. Reversing the storage direction of this pipe preserves pressures to within 1e−6 Pa and reverses the port flow rates to within 1e−8 kg/s, using both Euler and TR-BDF2. The absolute mass defect remains below 1e−8 kg per time step and the cumulative defect stays at 1e−7 kg. [Network tests](../../../../back/crates/gazflow-core/tests/transient_network.rs)

For the same final withdrawal, extending the ramp from 1 h to 4 h reduces the absolute difference between transient and steady-state flow rates at the inlet from 5.14574e−4 to 1.28884e−4 kg/s. The mesh and time step of 20 s remain constant. [Consistency protocol](../../../../back/crates/gazflow-core/tests/transient_network.rs)
