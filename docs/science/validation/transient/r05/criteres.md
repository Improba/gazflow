# R05 benchmark criteria before testing

The reference case restarts reservoir B07 with a fixed volume of 1 000 m³. Ideal gas has a uniform temperature of 300 K and a specific heat capacity of 500 J/(kg·K). The absolute pressure is `150 m` Pa with mass `m` kg. The storage domain ranges from 7 200 to 20 000 kg. Each port is limited to 10 kg/s. The initial mass is 18 000 kg. The benchmark network contains two nodes at the same elevation connected by a resistance with a diameter of 0.2 m and a drag coefficient of 192, without any dedicated storage.

## Downstream pressure imposed, no supply

The downstream pressure is 2 400 000 Pa absolute. The equilibrium mass is therefore `a = 16 000 kg`. With section `A = π D² / 4`, volume `V`, and coefficient `ζ`, the unsmoothed pressure loss law and its continuous solution provide results until pressure equalization is achieved.

```text
κ = A √(2 R T / ζ) / V
q = κ √[m (m − a)]
dm/dt = −q
m(t) = a cosh²[acosh(√(18000 / a)) − κ t / 2]
```

The substitution `m = a cosh²(y)` yields `dy/dt = −κ/2`. This reference ignores the motor flow rate regularization. It is never used to compute the flow transmitted to the reservoir.

Over 240 s, compare time steps of 60, 30, and 15 s using the explicit midpoint method. At each halving of the time step, the absolute error on the final storage must decrease by a factor exceeding three. The expected convergence factor is four. At 15 s, the errors at each published instant must remain below 1 kg and 150 Pa, i.e., less than 0.006% of the initial storage. At each time step, verify the pressure drop to within 0.1 Pa using the unsmoothed formula and a strictly positive flow rate that decreases. The case of equal pressures must remain steady state.

## Withdrawal imposed

- With an input of 2 kg/s, a demand of 5 kg/s, and ten steps of 400 s, the threshold is reached at 3 600 s. The restitution interval must contain this instant and have a maximum width of 0.1 s when rounded. At 4 000 s, expect 7 200 kg in storage, 1 080 000 Pa absolute, 8 000 kg injected, 18 800 kg withdrawn, and 1 200 kg unserved. The network receives 5 kg/s, then 2 kg/s, once the threshold is reached.
- With inflow equal to withdrawal of 5 kg/s, the linepack remains constant. A 100 s interruption results in a loss of 500 kg. A restart at 5 kg/s maintains the new linepack. Without transfer, at 18,000 kg, wait for 2,700,000 Pa at both nodes.
- The tolerances for inventory and cumulative mass comparisons at imposed flow are 0.000001 kg. The reference pressure of the reservoir has a tolerance of 0.001 Pa.

## Common criteria

At each step and for each time series, the absolute mass residual must be below 0.000001 kg. Verify the signs of the two nodal injections at 0,000000001 kg/s. The positive flow rate directed from the reservoir to downstream must match the withdrawal allowed by the reservoir and must be opposite to the injection at the downstream node.

Reject any inventory outside bounds, a non-positive or infinite time step, a negative demand, a backpressure causing gas reversal, a capacity exceeded in pressure mode, or a time step crossing equilibrium. In flow mode, any contact with a bound within a time step requires subdivision. No rejected time step should produce an accepted state. These tolerances are numerical verification criteria on a synthetic benchmark.
