# R21 · Autonomous two-output rupture model

## Object and scales

A sharp instantaneous cut creates two full-section outlets. Both jets are assumed free, without interaction, without storage in the cut. No matter passes from one pipe side to the other. The perfect gas at rest and the reference dimensions are those of the [benchmark E06](../detente/README.md): p₀ = 5.13 MPa absolute, T₀ = 283.15 K, γ = 1.4, R = 8,31446261815324/0,0280134 J/(kg K), L = 61.654 m and A = π (0.0408 m)²/4. The back pressure is 0.1 MPa. No friction or heat transfer is present. The branched geometry is synthetic. Each side initially contains 4.92044 kg.

```text
fond G            lèvre G   lèvre D            séparateur        fond B
  |======= L, A ======|       |===== L/2, A ======+=== L/4, A/2 ===|
                                                 +======= 3L/4, A/2 ========|
                                                                       fond C
  <--------- xG                                  xD --------->
```

Solve the [conservative Euler equations](../detente/paroi/README.md) in units of L, c₀ = √(γRT₀), p₀. Time is expressed in L/c₀, mass densities in p₀/c₀². The abscissa increases from each lip toward the bottom. Therefore, the ejection velocities are negative on both sides. The momentum quantities returned per side are oriented along these local axes, opposite in global coordinates.

## Scheme and connection

We restart the scheme from [decompression E06](../detente/paroi/euler.py) on a uniform mesh. The conservative averages U = (ρ, ρv, E) yield p = 0.4 (E − ρv²/2). We reconstruct ρ, v, p using minmod, with zero slope at walls and bottoms. The Rusanov flux uses the maximum of |v| + c, with F = (ρv, ρv² + p, v(E+p)). At the bottoms, the mirror state cancels mass and energy fluxes. Each wall provides its own flux F(U★) using the last local invariant v − 5c. We have c★ = (5c − v)/6, v★ = −c★, p★ = p(c★/c)⁷. This model imposes a sonic expansion; it does not resolve jet formation. A backpressure that is non-positive or greater than or equal to p★, an interior that is subsonic, a non-positive density or pressure, a non-finite state, or a CFL exceeding 0.45 terminates the run. These computation checks do not detect a physical phase transition.

The junction represents a fixed longitudinal partition dividing a cross-section into two equal parallel passages. The trunk retains a single transverse average. It sees the first averaged primitives from both branches for its last slope; each branch sees the last cell of the trunk for its first slope. We compute two Rusanov fluxes, one per half-face of the separator. Each branch receives its own flux, and the trunk uses the average of the two. Thus, mass, axial momentum, and energy are exactly conserved at the discrete level. The model implies numerical mixing within the shared cell. It imposes neither a common static pressure across the three traces nor an empirical loss law. This is not a bend, section change, or industrial junction law.

Both Heun stages are evaluated with Δτ/Δx = 0.2. For each section of relative area a, the state integral is a Σ Uᵢ/N. Subtract the initial integral and a Σ Δτ (F₀ − Fₙ), with fluxes averaged over both stages. The check for each side recalculates this residual using only the open end at the break and the closed outer ends. The splitter check compares the three flux integrals. Conversion to SI multiplies the components by ALp₀/c₀², ALp₀/c₀ and ALp₀.

## Independent controls and refinements

At τ = 5/8, the unperturbed solution is the same in both branches at equal distance from the cut. The reference cells are [analytical averages conserving mass](../detente/amorcage/ideal.md). The pressure p(U) is compared to the pressure of this average, weighted by volume. The exact emitted mass [amounts to 1,029903285 kg](../detente/detente.py) on each side. At τ = 2.5, the reference is replaced by the average of the two daughter cells of the next grid before computing the pressure. The observed order is log₂(e_N/e₂N). Δτ and Δx change together. The reduction of discrepancies between grids neither proves uniqueness of the limit solution at the separator nor validates the physical correctness of the connection.

Another exploratory reference concerns the return of the first reflected front in the straight tube. It follows v − c = (2ξ − 5)/3 in the expansion fan, where ξ = x/τ. Hence dξ/d ln τ = −(ξ + 5)/3. From the closed end at distance d, the front starts at ξ = 1 when τ = d, then reaches the rupture edge ξ = 0 at τ = d (6/5)³. This time is 1.728 for the straight tube. On the short branch d = 3/4, an initial disturbance transmitted without delay at the junction would reach the edge at τ = 1.296. The numerical calculation diffuses the fronts. These times do not define instrumental detection thresholds.

## Exploratory complement, reference after reflection in the right pipe

We extend by symmetry about the bottom. As long as the characteristics considered originate from the two initial expansions and not from the region influenced by the lip, the [Euler invariants](../detente/amorcage/ideal.md) allow computing the isentropic solution in the reflected zone. For this derived check, we set

```text
r = (5 − v − 5c)/10         s = (5 + v − 5c)/10
c = 1 − r − s               v = 5(s − r)             p = c⁷
λ₊ = 1 − 6r + 4s            λ₋ = −1 − 4r + 6s
```

We seek the position X and time T as functions of r and s. At constant s, Xᵣ = λ₋ Tᵣ. At constant r, Xₛ = λ₊ Tₛ. The equality of cross derivatives yields c Tᵣₛ = 3(Tᵣ + Tₛ). At s = 0, the reflected characteristic found above imposes T(r,0) = (1−r)⁻³. By symmetry, T(0,s) = (1−s)⁻³. We verify by substitution that

```text
z = rs/c                    T = (1 + 6z + 6z²)/c³
X = 1 + I(r,s) − I(s,s)
I(r,s) = λ₋T + 2(1 − 6s + 6s²)/c² + 8b(1 − 2s)/c³ + 6b²/c⁴
b = s(1−s)
```

The formula for X results from integrating λ − Tᵣ from the bottom X(s,s) = 1. The [calculation tests](test_retour.py) verify the two boundaries, the two characteristics, and the rejections. The [reference](retour.py) inverts T then X by dichotomy within the triangle 0 ≤ s ≤ r ≤ 1/6. This restriction excludes invariants that would be governed by the behavior downstream. At τ = 2.5, r = 1/6 yields x ≈ 0.12188. Only 1/4 ≤ x ≤ 1 is retained. Here, the analytical pressure at the center is compared to the conservative cell-average pressure, in a regular zone. The error includes this sampling difference. This check makes no use of mixing laws nor separator approximations.

## Friction complement

The variant follows the [E06 wall-adiabatic law](../detente/paroi/README.md). A half-step of dimensional duration δt is applied before and after Heun. With constant density and total energy, the velocity in m/s decreases from u to u/(1 + α), where α = δt f |u|/(2 Dᵢ). The impulse of braking is separately added to the balance, representing the integrated variation of momentum within the volumes. The Darcy factor is 0.010. The diameters Dᵢ are 0.0408 m for the two main pipes and 0.0408/√2 m for the branches. The equivalent representation of passages through circular tubes of half-section neglects connection losses. The dissipated kinetic energy remains in the gas. The [protocol complement](complement.en.md) separates this control from the initial results.
