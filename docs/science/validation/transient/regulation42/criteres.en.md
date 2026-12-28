> English translation. [Original evidence file](criteres.md) preserved verbatim.

# R03 and R05, finite-time control protocol

Written on December 21, 2026, prior to the calculations of the two scenarios. This synthetic reference extends the [frictionless benchmark](../manoeuvres40/README.md). It neither modifies the data nor the decisions.

## Data and commands

Horizontal pipe of 1 600 m, cross-section A = 0.25 m², diameter D = √(1/π) m. Ideal gas isothermal at 320 K, R = 500 J/(kg K), cp = 1 750 J/(kg K), c = √(RT) = 400 m/s. No convection. Constant Darcy friction factor λ. Ideal tank of 400 m³, absolute pressure p = 400 M in Pa for M in kg, initial mass M = 11 250, domain [11 238, 12 000], two ports of 10 kg/s. Initial steady-state flow rate at 3 kg/s. At distance x from upstream, p²(x) = (4 500 000)² + λ c² 3² (1 600 − x)/(D A²).

A source at 6 MPa feeds a valve Cv before the pipe. Nominal diameter 100 mm, xT = xTP = 0.20, Fp = 1, Cv proportional to position u. Choose the nominal Cv such that the critical flow rate at u = 1 is 5 kg/s. The multiplicative factor of Cv is (27.3/3,600) × (2/3) × √(60 × 37.5 × 0.20) in kg/s. Check for critical flow regime on the actual calculation at each time step. The control reads the tank pressure at the last accepted instant. At 4,498,000 Pa or less, target 100%. At 4,498,800 Pa or more, return to 60%, initial position. Keep the target between the two thresholds. At each step, approach the target without exceeding it, at a constant speed of 40 percentage points per course duration. Prescribe the Cv value at the end of the step to the valve. The command dates indicate the threshold reading, while the end-of-course dates indicate the first position reached.

| Test | λ | Length from 60 to 100 % | Start at zero | Decision | Mass due to 16 s |
|---|---:|---:|---:|---:|---:|
| A, calibration phase | 0.020 | 2 s | 7 kg/s | 5 s | 68 kg |
| B, reserved | 0.030 | 4 s | 7.5 kg/s | 4 s | 66 kg |

Execute and control A before opening B, without adjustment on B. Restart from the complete state at the decision, including position and target.

* Maintain the point until 6 s. Require a rejection at minimum tank mass, a positive missing quantity, and a date within the first rejected step. Do not credit any value on this step and preserve the last served state.
* Return to 3 kg/s until 16 s. Require full delivery, without inventory backpressure. Verify opening, full course, recall, and return to 60% in that order. A new request must remain visible.

## Separate reference and criteria

Integrate the characteristics q ± pA/c of velocity ±c on another mesh with Courant number 1. Their derivative along the path equals −λ c² q |q|/(2 D A p). Use an explicit source at the start of each path. At left, impose the critical flow rate computed by position. At right, close by the implicit balance of the tank. Solve directly the scalar equation without using the solver or the B07 model. Interpolate the first scenario contact maintained between the masses upstream and downstream of the threshold. Test on 1 024 and 2 048 cells, require between the two references, at common dates in restart, up to 0.10 kg in tank, 0.04 kg/s at outlet, 100 Pa at head, and 0.03 s for events and contact. Compare the kernel to the fine reference.

| Euler cells implicit | Time step (s) | Tank mass (kg) | Outlet flow rate from pipe (kg/s) | Pressure after valve (Pa) | Dates (s) |
|---:|---:|---:|---:|---:|---:|
| 64 | 1/16 | 1.20 | 1.00 | 2 000 | 0.60 |
| 128 | 1/32 | 0.80 | 0.75 | 1 500 | 0.40 |
| 256 | 1/64 | 0.50 | 0.55 | 1 100 | 0.25 |

Apply upper bounds to absolute deviations over all steps in the restart branch, including the common point. Also require a strict decrease in the maximum mass deviation. Compare commands, end-of-travel, and contact at minimum. The rejection hook width is one time step. For each accepted branch, cap the flow deviation at connections to 10⁻⁸ kg/s, the tank pressure to 0.001 Pa, and mass deficits or rejections to 10⁻⁹ kg. Cap the pipe balance error to 10⁻⁸ kg per time step and 10⁻⁷ kg in cumulative sum. Require a global error of at most 10⁻⁶ kg per time step and in cumulative sum, over the sum of the two tank inventories against measured inflows and demands. Preserve all negative decisions.
