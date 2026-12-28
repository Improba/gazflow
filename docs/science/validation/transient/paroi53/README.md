# C03 · Simultaneous exchanges between gas parcels and wall cells

In a pipe with zero flow, a gas parcel at 300 K covers two walls at 310 K and 290 K of equal surface. By symmetry, the heat received on one side compensates the heat given up on the other. After 600 s, sequential contact calculations lowered the parcel temperature to 299.520794 K. Simultaneous calculations maintain it at **300 K**, including when the pipe is reversed. The two walls evolve from 310 K to 307.822676 K and from 290 K to 292.177324 K, respectively.

The defect stemmed from the immediate use of the temperature modified by the previous contact. The global energy balance could close despite the bias. Therefore, [transport tests](../../../../../back/crates/gazflow-core/tests/transient_dynamic_thermal.rs) also impose temperature values, net flow, and invariance under reversal.

## Pressure-imposed benchmarks

Benchmarks isolate gas transport from hydraulic coupling. Each cell measures 1 m and adopts a diameter of 0.6 m and properties from [C03](../c03/README.md). The ground and distant field are initially at 300 K, with the distant field remaining fixed. The gas is ideal methane at 3 MPa, with a constant-pressure specific heat capacity of 2 200 J/(kg·K). Flow, slope, and pressure work are zero. A positive sign of Q indicates an inflow to the gas.

| Configuration | Duration | Successive Q | Simultaneous Q | Reference |
| --- | ---: | ---: | ---: | ---: |
| 10 kg at 300 K between two walls at 310 K and 290 K | 600 s | −10 542.529 J | 0 J | 0 J |
| Two lots of 2.5 kg at 310 K and 290 K on a wall at 300 K | 150 s | +61.796 J | 0 J | 0 J |

For a shared wall, each lot sees half of the cell's conductance G. The opposing powers cancel out at every instant. The wall and the ground remain at 300 K. With M = 5 kg, the solution for each lot is

```text
T±(t) = 300 ± 10 exp(−G t / (M cp))
```

The test reconstructs G directly from the film and the internal half-ring of the wall. At 150 s, the obtained temperatures are 308.143079 K and 291.856921 K. At 600 s, they are 304.396982 K and 295.603018 K. The control at 30 000 s also performs numerical subdivision. The temperatures must follow the solution to within 10⁻¹⁰ K, and the net integrated flow must remain below 10⁻⁷ J in absolute value.

Two complementary tests verify the discretization of a uniform lot of 5 kg into 1 and 4 kg, and then the reversal of three lots of 1, 7, and 2 kg at 285, 316, and 299 K respectively, facing two walls at 310 K and 293 K. The allowable errors are 10⁻¹⁰ K and 10⁻⁷ J. The first test also verifies the sign of a non-zero net exchange. The absolute residuals of the gas and wall balances are controlled at 10⁻⁶ J, and that of the ground at 10⁻⁵ J.

## Calculation of exchanges

The [transport](../../../../../back/crates/gazflow-core/src/quality/transport/thermal.rs) builds contacts on the mass coordinate. For lot i and cell j, the conductance Gᵢⱼ equals the gas-wall conductance of cell j multiplied by the portion of its mass covered by the lot. A capacity Cᵢ = mᵢ cpᵢ represents the entire lot, even if it touches multiple cells. Its composition and cp are frozen after pressure work is applied. The wall capacity comes from its geometry and material.

During the duration δ of this exchange, the indices a and b may represent either a lot or a wall. The contacts are reciprocal. The following linear system is obtained.

```text
Cₐ dTₐ/dt = Σᵦ Gₐᵦ (Tᵦ − Tₐ)      dT/dt = A T
λ = maxₐ (Σᵦ Gₐᵦ / Cₐ)             P = I + A / λ
T(δ) = exp(A δ) T(0) = Σₖ Pr(X = k) Pᵏ T(0)     X ~ Poisson(λδ)
```

The P lines are non-negative and sum to one. Each application of P thus forms weighted averages. The [radial kernel](../../../../../back/crates/gazflow-core/src/thermal/radial.rs) applies P through contact without a dense matrix. At iteration k, it credits a capacity of Gₐᵦ (Tᵦ − Tₐ)/λ joules and debits an equal amount from the same state. It accumulates these increments with the weight Pr(X > k), since the increment at rank k contributes to all higher-order powers. This formulation avoids deducing a small energy from the difference of two closely adjacent absolute temperatures. Each lot receives its accumulated energy in its enthalpy and then recovers its temperature by inverting the equation of state.

The weights originate from a Poisson recurrence and a backward sum. The series terminates as soon as a term drops below 10⁻¹⁸, at most at index 96. The calculation divides the interval to maintain λδ at most 16 per subdivision. Beyond 1,024 subdivisions required per exchange, it rejects the step and indicates that it should be reduced. When the entire mesh aligns a wall and a lot in an independent pair, the two-capacity exponential formula applied to C03 is directly used. Memory and per-term work scale linearly with the number of lots, cells, and contacts.

## Independent verification of the coupled system

The unit test `shared_contacts_follow_the_four_modes_of_a_five_capacity_chain` alternates three lots and two isolated walls in series. The five capacities amount to 100 J/K and each of the four contacts is worth 1 W/K. For i from 0 to 4, the eigenmodes of the isolated-end system directly provide

```text
θₖ = k π / 5        a₁,…,a₄ = 6, −3, 2, 1 K
Tᵢ(t) = 300 + Σₖ₌₁…₄ aₖ cos((i + 1/2) θₖ) exp(−2 (1 − cos θₖ) t / 100)
```

The comparison covers the five temperatures at 10⁻⁶, 25, 150, and 1,000 s with a tolerance of 10⁻¹¹ K. The energy defect must remain below 10⁻⁹ J. At 10⁶ s, the test requires numerical rejection and intact walls.

These verifications pertain to a reduced model with frozen capacities. A common temperature per lot remains an approximation. Fractionation with the soil and advection, variations in cp, and hydraulic coupling delay still require convergence studies. Synthetic cases with imposed pressure neither validate site parameters nor the actual cooling of a closed conduit. See also the [sealed conduit and three-day cycle](../c03/README.md).

## Reconstruction from the root

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test transient_dynamic_thermal -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --lib thermal::radial
```
