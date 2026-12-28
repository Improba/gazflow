# R21 · Discharge of a perfect gas tank, mass balance, and thermal exchanges

For a rupture with propagation and reflection, consult the [two-lip and tee model](../validation/transient/e06/ramifie54/methode.md). The flow rate at the lip is then derived from the local state of the pipe. The homogeneous tank below does not reproduce these waves.

[Comparison to 96 observations on two tanks](../validation/transient/e06/cuve/README.md) · [Calculation program](../../../back/crates/gazflow-core/examples/vessel_discharge.rs)

The [autonomous Rust module](../../../back/crates/gazflow-core/src/blowdown.rs) computes the mass, temperature, and pressure of a rigid tank discharging through a convergent nozzle. It timestamps the end of sonic flow and the first pressure equilibrium when it occurs in finite time. The tank can be isolated, the gas maintained at constant temperature, or the conductance fixed to a wall initially at the gas's initial temperature. **This benchmark is not qualified for accident scenarios.** The [tank study](../validation/transient/e06/cuve/etude/README.md) presents the three constant-cross-section assumptions in the interface, CLI, and API. The module remains independent of the network solver. The [rejection E06](../validation/transient/e06/README.md) remains in force.

## Adiabatic tank and common nozzle law

The tank of volume V is thermally isolated. It contains a perfect gas with uniform properties at rest on the tank scale, with specific heat constant R and ratio γ = cp/cv constant. The model assumes that mixing and internal acoustic equilibrium occur rapidly compared to discharge. Unlike the [isothermal storage](11-reservoir.md), temperature is an unknown. With q positive toward the outlet, the total enthalpy carried per unit mass equals cp T. It already includes the kinetic energy of the jet at the outlet section and the pressure work.

```text
p V = m R T             U = m cv T = p V/(γ−1)
dm/dt = −q              dU/dt = −q cp T
T/T₀ = (m/m₀)^(γ−1)     p/p₀ = (m/m₀)^γ
```

Substituting U into dU = cp T dm gives the last pair of relations. Subscript 0 denotes the start of the segment. The transfers in the report are differences in inventory between the endpoints. A separate quadrature of the flow rates checks the balances.

The effective cross-sectional area A, in m², varies linearly between two non-negative values. The back pressure b is constant over the segment. The nozzle is isentropic and quasi-steady state. With d = (γ−1)/2 and M the Mach number at the exit, the [isentropic relations](https://www.grc.nasa.gov/www/k-12/airplane/isentrop.html) and the [NASA flow rate law](https://www.grc.nasa.gov/www/k-12/airplane/mflchk.html) yield, for A > 0 and b ≤ p,

```text
r* = (1+d)^(−γ/(γ−1))
M = 1                                      si b/p ≤ r*
M = sqrt(((p/b)^((γ−1)/γ)−1)/d)           sinon
q = A p sqrt(γ/(RT)) M (1+d M²)^(−(1+d)/(2d))
```

This report critically links the throat pressure to the total pressure in the tank. For γ = 1.4, it amounts to approximately 0.528. The [pressure regulator in a tube](../validation/transient/e06/detente/README.md) relates the sonic pressure at the exit to the initial tube pressure at rest via a wave invariant. The two geometries yield distinct laws.

### Why do the tube and the tank give two critical pressures?

In the tank, pressure is assumed uniform upstream of the nozzle. In the [isolated tube benchmark](../validation/transient/e06/tube49/README.md), the propagation of the wave determines the state at the exit. Nitrogen is modeled as a perfect gas with specific heat ratio γ = 7/5. At each opening, the sonic condition and the fan invariant yield a speed equal to 5/6 of the initial speed a₀. Thus, the pressure at the lip is therefore (5/6)⁷ of the initial pressure, amounting to approximately 0.279. The flow rate at the outlet remains constant within this window.

For a cut at distance b from the left end in a tube of length L, the [tube control](../../../back/crates/gazflow-study/src/tube.rs) stops at (216/125) min(b, L − b) / a₀. This is the first reflection return at the cut. The ratio provides absolute pressures in Pa and the total mass ejected through both outlets in kg. The [comparison with measurements](../validation/transient/e06/tube49/mesures/README.md) focuses only on the half corresponding to the experimental setup. The [steel calculation](../validation/transient/e06/tube49/paroi/README.md) uses a real equation of state and a distinct thermal balance.

## Calculation of an adiabatic segment

`Blowdown::new(V, R, γ, p, T)` uses SI units, absolute pressures, and temperatures in K. Parameters are strictly positive and finite. The retained range, 1.1 ≤ γ ≤ 5/3, matches that of the perfect gas benchmark. `outlet(A, b)` evaluates the operating mode, M, q, and the exported power in W. At zero cross-section, the nozzle is closed, even if b > p. An opening with b > p is rejected because no downstream supply is modeled.

`advance(segment, max_step_s)` applies a pipe segment of strictly positive duration. Successive calls allow cross-sectional jumps and pressure backstops. The timestamps, in seconds since the beginning of each pipe segment, are omitted if the threshold is not met. An initial equality of pressures holds at 0 s. A closure is not a regime exit due to pressure crossing. In case of error, the tank retains its previous state.

We define Θ(t) = ∫₀ᵗ A(s) ds and n = γ/d. As long as M = 1, the exact solution is

```text
B = d sqrt(γ R T₀) (1+d)^(−(1+d)/(2d)) / V
p = p₀ (1+B Θ)^(−n)
Θ* = ((p₀ r*/b)^(1/n) − 1) / B
```

If the threshold is reached, the second-degree polynomial Θ(t) is inverted to date the transition. Then, at the beginning of the subsonic regime, we set Tᵦ = T₀ (b/p₀)^(2/n), the equilibrium temperature. The unknown y = √d M eliminates the root of the pressure differential near stall.

```text
χ = Θ sqrt(d γ R Tᵦ) / V
p = b (1+y²)^(n/2)
dy/dχ = −(1+y²)^(1−1/(2d))
```

The classical fourth-order Runge-Kutta integrator advances over time steps of duration at most `max_step_s`, subdivided to limit Δχ to 0.05. The calculation rejects more than one million subsonic time steps per pipe segment. Upon crossing y = 0, a dichotomy of 55 iterations on the last increment followed by inversion of Θ yields the equality date. The flow rate remains zero until the end of the segment. The dichotomy localizes the zero of the numerical step. Its resolution does not bound the integration error.

## Isothermal tank with heat input

`IsothermalBlowdown::new(V, R, γ, p, T)` defines another ideal experiment. The wall provides heat instantaneously to maintain T at its initial value. The nozzle remains isentropic. `outlet(A, b)` conserves the same law. The units, the domain of γ, the rejections, and the segmentation into segments are identical. `advance(segment)` solves the integrated law without time steps.

We denote Δm = m₀ − m as the evacuated mass, Q as the heat received by the gas, and E as the sum of the total enthalpies exported. Since T remains constant, the first law in the tank gives

```text
Δm = V (p₀ − p)/(R T)         E = cp T Δm
U − U₀ = −cv T Δm = Q − E    Q = R T Δm = V (p₀ − p)
```

The field `wall_heat_j` provides Q in joules, positive toward the tank. `discharged_energy_j` provides E. As the inventory decreases, E exceeds the internal energy loss by the amount supplied by the wall. The required thermal power equals q R T. Neither the wall temperature nor its capacity to provide this power is determined by this model.

By setting S = √(γ R T)/V, the sonic regime obeys dp/dΘ = −K p.

```text
K = S (1+d)^(−(1+d)/(2d))
p = p₀ exp(−K Θ)
Θ* = ln(p₀ r*/b) / K
```

In subsonic regime, with y = √d M and p = b (1+y²)^(n/2), the flow rate is substituted into dp/dΘ = −R T q/(V A). For Θᵢ and yᵢ at the inlet of this regime, we obtain

```text
α = 1/(γ−1) − 1/2           C = S √d / γ
F(y) = ∫₀ʸ (1+x²)^α dx
F(y) = F(yᵢ) − C (Θ − Θᵢ)
```

Equilibrium occurs at Θ = Θᵢ + F(yᵢ)/C. Before this threshold, F increases strictly and the inversion over [0, yᵢ] is achieved through 55 dichotomies. The integral relation is exact. The evaluation in double precision uses the built-in binomial series, term `binom(α,k) y^(2k+1)/(2k+1)`. For the admitted γ, 1 ≤ α ≤ 9.5 and y² ≤ 1/3. Starting from k = 10, the absolute ratio of two successive terms is at most 1/3. The calculation retains at most k = 48 and terminates earlier if the numerator of a term is below the machine epsilon times the sum.

## Finite conductance and wall at imposed temperature

The [wall calculation](../../../back/crates/gazflow-core/src/blowdown/finite.rs) retains an effective cross-section A and a constant back-pressure pᵦ. We denote H = UA as the global conductance in W/K, independent of the outlet cross-section. The wall maintains the initial gas temperature T₀. The homogeneous ideal gas loses the positive mass flow rate ṁ given by the common nozzle. Internal energy U equals m cᵥ T = pV/(γ−1). The outgoing flow carries the total stagnation enthalpy, from which the SI unit balances are derived.

```text
dm/dt = −ṁ                  dQ/dt = H (T₀ − T)
dU/dt = dQ/dt − ṁ cₚ T      m cᵥ dT/dt = dQ/dt − ṁ R T
```

Temperature rises as soon as the wall power exceeds ṁ R T. The wall can then delay the passage of a threshold beyond the isothermal time, as shown on [the 20 W/K example](../validation/transient/e06/cuve/etude/README.md). Thus, the two limits do not constitute a general bounding interval.

With t★ = V/(A a₀), x = m/m₀, y = U/U₀ = p/p₀, D = x − y, q = ṁ t★/m₀ and λ = H T₀ t★/U₀, the derivative with respect to t/t★ yields

```text
x′ = −q                 y′ = (λ D − γ y q)/x
D′ = (γ−1)q − (γq + λ) D/x            T/T₀ = y/x
```

The calculation conserves D to resolve small temperature differences. For an implicit Euler step of reduced duration h, L is the reduced mass loss, and X and D₀ denote the values at the beginning of this step.

```text
x = X − L              D/x = [D₀ + (γ−1)L] / [x + γ L + h λ]
y = x − D              L = h q(x,y)
```

The right-hand side of the last equation decreases with L. The search interval ranges from zero to min(X − pᵦ/p₀, h X). Fixed-point iterations are bounded and relayed by dichotomy. The outgoing heat and enthalpy are separately integrated to the same states as mass.

The step is limited to t★/256. For hλ < X, the reflection of the half-step implicit realization achieves the midpoint method. For hλ ≥ X, the calculation extrapolates two half-implicit Euler steps and one full step to dampen rapid relaxation. If sign checks, decreasing pressure, or back-pressure controls fail, the full implicit Euler step serves as a fallback. The observed second-order behavior before this fallback does not automatically extend near equilibrium.

At pressure equal to pᵦ, the flow rate is zero. As long as the gas is colder than the wall, the heat it receives would raise the pressure. With H strictly positive, the model thus asymptotically approaches the state p = pᵦ and T = T₀. It does not explicitly reach this equilibrium. The sonic passage and the target are separately searched for using dichotomy.

The [SI unit tests](../../../back/crates/gazflow-core/tests/vessel_exchange.rs) integrate m, U and Q using fourth-order Runge-Kutta with an expression of flow rate in terms of pressure ratio. At 22 s, after the sonic transition, the pressure differences computed at 40 000 time steps amount to 0.09457, 0.02364 and 0.00591 Pa for maximum time steps t★/256, t★/512 and t★/1 024. The first heat difference equals 0.00597 J. The scanning of 105 cases checks signs and balances. The [comparison with Dutton and Coverdill readings](../validation/transient/e06/cuve/echange53/README.md) remains exploratory. The actual heat transfer surface and real conductance are not identified.

## Internal verification

```sh
docker compose run --rm --no-deps back cargo test -p gazflow-core --test blowdown -- --nocapture
```

Under adiabatic conditions, the [tests](../../../back/crates/gazflow-core/tests/blowdown.rs) compare sonic blowdown for γ = 7/5 against the integer powers −5, −2 and −7 of 1+B Θ for m, T and p. In the subsonic regime for γ = 3/2, the antiderivative of −dχ/dy is y + y³/3. The calculation imposes a transition from y = 0.4 to 0.2 in one second with b = 100 kPa, V = 1 m³, R = 300 J/(kg·K) and Tᵦ = 288 K. The exact final pressure is 112 486.4 Pa. The ratio of errors between two successive resolutions must remain between 13 and 19.

| Time step of one second | Absolute error on pressure (Pa) |
| ---: | ---: |
| 8 | 1.011 × 10⁻⁴ |
| 16 | 6.248 × 10⁻⁶ |
| 32 | 3.884 × 10⁻⁷ |
| 64 | 2.424 × 10⁻⁸ |

Two opposing ramps control the dates of the two transitions through the same primitive. A composite Simpson's quadrature of mass and energy flows over 1,024 intervals verifies the transfers at 10⁻⁸ relative accuracy for γ = 1.1, 1.35, and 5/3. Other controls cover continuity at the critical threshold, closure, restart after a drop in b, and rejections.

In isothermal conditions, the tests verify the sonic exponential, the two transition dates for γ = 7/5, and the first law at 10⁻¹⁴ relative accuracy. Two independent primitives control the polynomial case and a case with non-integer exponent.

```text
γ = 7/5   F(y) = y + 2y³/3 + y⁵/5
γ = 3/2   F(y) = [y √(1+y²) (5+2y²) + 3 asinh(y)] / 8
```

For γ values of 1.1, 1.24, 1.35, 1.4, and 5/3, the final pressure and heat calculated by a single segment and by twenty sub-segments of the same ramp agree to 10⁻¹³ relative. Restart with an alternative back-pressure, flow cessation at equilibrium, valve closure, and reflux rejection are also tested under isothermal conditions.

These thresholds satisfy the selected equations. They have no experimental validity. The three models neglect wall thermal dynamics, internal waves, actual disk opening, pressure losses, shocks, external jets, real gases, and phase changes. They do not verify that mixing and quasi-steady conditions are satisfied. Independent experimental validation and expert review remain necessary.
