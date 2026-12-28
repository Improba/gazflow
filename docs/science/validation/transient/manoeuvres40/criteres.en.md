> English translation. [Original evidence file](criteres.md) preserved verbatim.

# R03 and R05, protocol halted before engine tests

On December 21, 2026, a synthetic scenario distinct from [case without regulator](../r05/pipe/README.md). Flow rates and pressures are given in kg/s and absolute Pa. Perfect gas at 320 K, R = 500 J/(kg K), c = 400 m/s. The source at 6 MPa feeds a regulator at 4.5 MPa limited to 5 kg/s, followed by a horizontal pipe of 1,600 m and 0.25 m² discharging into a 400 m³ tank. Convection and friction are negligible. The tank initially contains 11,250 kg, with its domain ranging from 11,238 to 12,000 kg; both ports admit 10 kg/s each. Initial equilibrium is at 3 kg/s and 4.5 MPa after expansion. At zero time, the tank withdrawal increases to 7 kg/s. Two decisions originate from the state reached at 5 s.

- Maintain 7 kg/s until 6 s. Reject the first time step incompatible with full service, without extending a non-delivered flow rate.
- Return to 3 kg/s starting at 5 s. Serve 68 kg over 16 s, without any contact or instantaneous state change. The regulator must nevertheless engage into cutoff after the reduction and then resume pressure regulation.

## Physical linear reference

Let x = mass of tank − 11,250 kg. The pressure variation of the tank is 400x. The waves a and b sum to the flow rate variation and differ by the pressure variation divided by 1,600. At the outlet, b = a − x/4 and x' = 2a − x/4 − (suction − 3). At the regulator, for an incident wave b delayed by 4 s, pressure imposes a reflected wave b and cutoff imposes 2 − b. Retain the smaller of the two and delay it by another 4 s to obtain a. The history before zero is null. Before 8 s, at full demand, x = −16(1 − exp(−t/4)). The first theoretical contact thus occurs at 4 ln 4 = 5.545177 s. The regulator switches at 4 + 4 ln(4/3) = 5.150728 s for both decisions. After reduction, at 8 s the first reflection reaches the tank. The second upstream cutoff is expected at 13.74992 s, and the final inventory is 11,249.3181 kg (trapezoidal integration of the delayed equation at 1/65,536 s, without the solver).

## Acceptance decision

Euler implicit scheme on 64, 128 and 256 pipes, time steps respectively 1/16, 1/32 and 1/64 s. On each mesh, check both decisions, each accepted step, the number and order of switches, including after reflection. Compare the first sampled instant in the new mode to the theoretical date at 0.25 s accuracy, then 0.15 and 0.10 s. The first impossible service step must bracket the discrete contact and end within less than two steps of the theoretical contact. Require a step width of a single step. For restart, require a maximal mass deviation in all samples of 1.2 then 0.8 and 0.5 kg against characteristics (480, 320, 200 Pa), strictly decreasing. Verify the numerical reference against the two announced dates at 0.0001 s accuracy, the final mass at 0.0001 kg accuracy, and the first return by the solution before 8 s.

At every accepted step, port connection error at most 10⁻⁹ kg/s, pressure error at most 0.001 Pa at the tank and on the regulated branch, flow rate at the valve error at most 10⁻⁸ kg/s. No service loss or rejected supply beyond 10⁻⁹ kg. Pipeline balance defect at most 10⁻⁸ kg per step and 10⁻⁷ kg in cumulative sum. Global defect at most 10⁻⁶ kg per step and in cumulative sum, counting measured inflow upstream and requested withdrawal. Any exit from the domain or additional invalid switch invalidates the test. Keep the initial meshes and initial rejections.
