> English translation. [Original evidence file](protocole.md) preserved verbatim.

# R08 · Protocol before measurement

A single system connects N pipes through N − 1 closed valves. Each pipe has two 1 800 m cells, a 0.25 m² cross-sectional area, a prescribed upstream pressure and a prescribed downstream withdrawal. Ideal gas at 256 K, R = 512 J/(kg·K). Local inertia, with no friction or convection. At hour h, for u = x/L, the reference is p = 3 145 728 − 16 384 h − u Pa abs, ρ = p/131 072 kg/m³ and q = 5 + h/4 + (u − 1)/32 kg/s. The mass per pipe is 900 p(h, ½)/131 072 kg.

For each time step of 2 then 24 h, increase N from 1 to 16, 256, 2 112. Compare the conservation of the final outlet detail and that of all hourly outlet details. Observe all states in both cases. Each point is executed in a new process and compares the linepack to a single pipe on the same time horizon.

Use implicit Euler with a one-hour time step. Set relative tolerance to 10⁻¹⁴ and continuity tolerance to 10⁻¹². Reject any loss of coverage, reduction, rejected attempt, additional step, unexpected or missing output, finite controlled value, non-zero flow rate in a link, and any absolute deviation exceeding the following limits at any hour.

| Quantity | Limit |
| --- | ---: |
| Node pressures and pipe point pressures | 0.001 Pa |
| Density at points | 10⁻⁸ kg/m³ |
| Flow rates at pipe points | 10⁻⁹ kg/s |
| Global inventory versus analytical reference and N times the unit calculation | 10⁻⁶ kg |
| Net mass at boundaries versus −112.5 N kg per hour | 10⁻⁶ kg |
| Global balance per time step | 10⁻⁸ kg |
| Cumulative global balance | 10⁻⁷ kg |
| Maximum continuity defect in cells | 10⁻¹⁰ kg/s |

Measure the elapsed computation time including creation and checks, and the Linux process peak residency. A missing or zero measurement invalidates the acceptance test. Only one run on a shared machine, Docker limited to two CPU cores and 6 GiB. No speed target or memory gain.
