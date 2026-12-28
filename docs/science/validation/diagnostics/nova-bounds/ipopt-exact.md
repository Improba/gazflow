# Verification of the steady-state NLP NoVa

## Threshold school case

The synthetic network contains a source at 4,000,000 Pa absolute, a piston electric station, and a horizontal pipe of 20,000 m length, internal diameter 0.4 m, and roughness 0.0001 m. Delivery requires 2 kg/s and a pressure of at least 4,400,000 Pa absolute. The initial setpoint is 4,200,000 Pa. The ideal gas has a specific heat capacity of 500 J/(kg·K), a specific heat of 1,750 J/(kg·K), and a temperature of 300 K. Friction uses the fully rough Colebrook limit. [Conventions](../../../model/00-conventions.md) · [Pipe law](../../../model/02-pipe.md)

At fixed flow rate, the threshold is the square root of the sum of the square of the minimum delivery pressure and the Weymouth pressure loss in Pa². The independent calculation yields a discharge pressure of 4,403,102.266949 Pa absolute. The evaluation of the isentropic compression work, divided by the adiabatic efficiency of 0.8 and multiplied by the mass flow rate, gives 36,504.037732 W at the shaft. Phase 2 achieves 4,403,102.267000 Pa and 36,504.037737 W. The test imposes an independent restart with derived controls, a check of the pressure and flow rate at the single anchor, and then classifies the problem `NotFound` where the station is capped at 4,300,000 Pa. The best iterate of this second problem retains its coordinates, controls, and phase 1 deviations. [Independent calculation in the test](../../../../../back/crates/gazflow-core/tests/nova_nlp.rs)

## Equations and derivatives

Each named boundary has a flow variable. The initial simulation anchor is used to initialize and normalize the calculation. Its pressure is a variable in the NLP and its flow respects the designated interval as for all other boundaries. Node balances include fuel and are imposed at each origin node, including within a contracted group. Flow rates in branches without loss remain explicit in these balances. Device laws come from the steady-state assembly. The constrained form fixes discrete modes, then replaces the setpoint of each in-service device with its physical margins. An imposed loss resistance satisfies a quadratic equality on the pressure difference and a dissipative constraint on the product of flow and this difference. [GasLib Resistance Model](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10)

The first phase minimizes the sum of normalized non-negative deviations at operation boundaries. The second phase sets these deviations to zero and minimizes mechanical power or combustible gas. For complementarity, both margins remain non-negative and their product is successively bounded by decreasing values. The final value is the square of the smallest normalized tolerance for pressure, flow rate, or rejection. Final residuals are assessed by independent simulation. A local result from Ipopt preserves the computed status, even if its economic phase fails and the candidate returns to the phase point 1. Only the independent verifier can declare a feasible nomination. [Plan §4.8](../../../../plans/plan-noyau-v2.md#48-validation-of-nomination-nova)

The gradients and the Hessian of the Lagrangian are assembled with duals of order 2 by local blocks. The Jacobian and the lower triangle of the Hessian have a precomputed sparse structure, provided to Ipopt via the C interface. The Hessians are analytical on active differentiable branches. At corners of piecewise laws, the code resumes the deterministic branch from the kernel. States near a branch change are revalidated with the exact simulation laws. [C Interface to Ipopt](https://coin-or.github.io/Ipopt/INTERFACES.html)

The ideal direct path differentiates its properties analytically. For a non-ideal gas, the NLP uses derivatives of the selected EOS interpolant within its calibrated domain. Series stations and parallel mixers require a thermal axis. The calculation folder retains the specification of the interpolant, its source fractions, and the NLP's fingerprint. The case of a valve-equipped pipe tests a lookup in the GERG table followed by a replay using direct GERG EOS. The simulation verification's fingerprint and tolerance are distinct. The direct GERG does not expose within this kernel the derivatives necessary for an analytical Hessian of all laws. It remains available for verification with its own calculation chain.

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --features nlp-ipopt --test nova_nlp -- --nocapture
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --features nlp-ipopt --lib nova::nlp
```
