# Manufactured hydraulic residuals, protocol before computation

This V3 check extends the [standing wave](../transient/l6-synthetic.md).
Apply the production [cell residuals](../../../../back/crates/gazflow-core/src/transient/pipe.rs)
to exact samples of two smooth, forced solutions. Measure **local
truncation in rate units**, separately for continuity and momentum, before
any nonlinear solve. This cannot establish global convergence, stability,
physical accuracy or network performance. No field data or fitted parameters
enter the check.

## 91. Forcing and expected orders

Use an ideal gas at 300 K with specific gas constant 500 J/(kg K),
χ = 150000 m²/s² and isothermal density ρ = p/χ. Use diameter D = 0.8 m,
area A = πD²/4, constant Darcy factor λ = 0.016, efficiency η = 0.94,
g = 9.80665 m/s², uniform elevation gradient b and convection switch C.
The exact pressure p and oriented mass flow q below use SI units.
By differentiating the fields in the [continuous equations](../../../plans/plan-noyau-v2.md#43-pipe-transient-regime-isothermal-euler)
with the [pipe efficiency](../../model/02-pipe.md#momentum-balance-within-a-cell),
prescribe the two distributed sources

```text
S₁ = A p_t / χ + q_x                                         [kg/(m s)]
S₂ = q_t + A p_x + C χ (2q q_x / p − q² p_x / p²) / A
     + λ χ q |q| / (2 D A η² p) + A g b p / χ                [kg/s²].
```

Evaluate these expressions at the cell midpoint. Never obtain a source
from a discrete residual, a numerical derivative or a reference run.
Use the production stage histories with exact endpoint samples and no
carried mass defect. Divide continuity by cell length ℓ. Multiply the
signed momentum residual by −A / [(p_left + p_right) ℓ_e] using current
pressures, s = 2 g b ℓ / χ and ℓ_e = ℓ expm1(s)/s with limit ℓ.
This converts pressure squared to the rate of change of mean flow.

For step h let γ = 2 − √2 and d = γ/2. Test Euler and **both** stages
of [TR-BDF2](../../model/07-numerics.md#tr-bdf2-and-continuity-diagnosis).
Subtract the end source for Euler and BDF. For the trapezoid, halve
both converted residuals and subtract the average of sources at the
start and at γh. The production stage with coefficient dh includes
both old and new spatial rates. Use exact intermediate states for BDF,
so no error from the preceding trapezoidal stage enters that check.

For smooth fields, endpoint means and centered differences have
second-order accuracy at the midpoint. The pressure and gravity part
of the converted momentum rate divided by A is exactly

```text
[(p_right − p_left) / ℓ] (s/2) coth(s/2)
  + (g b / χ) (p_right² + p_left²) / (p_right + p_left).
```

The first multiplier is 1 + O(ℓ²) and the pressure ratio in the second
term is p_mid + O(ℓ²). For a spatially uniform storage variable Y
(Ap/χ or q), Taylor expansion gives the leading time defects

```text
Euler       −h Y''(t+h) / 2
Trapezoid   −γ² h² Y'''(t+γh/2) / 12
BDF         −(1−γ) h² Y'''(t+h) / 6.
```

## 92. Fixed experiment and decisions

* Space. Set k = 2π / 4000 m⁻¹, b = 0.03 and u = t / (4 s).
  Use p = 4·10⁶ + 40000 sin(kx) + 20000 u cos(kx) and
  q = σ [110 + 24 cos(2kx) + 12 u sin(kx)].
  The fields are affine in time, so every stage differentiates both
  storage variables exactly. Keep h = 2 s and sample steps starting at
  0 and 2 s. Cover the entire 4000 m pipe with 16, 32, 64 and 128 equal
  cells. Test each combination of σ = ±1 and C = 0, 1 separately.
* Time. Keep a single horizontal 25 m cell, C = 1, σ = ±1 separately.
  Set ω = 2π / (32 s), p = 4·10⁶ + 20000 sin(ωt) and
  q = σ [110 + 30 cos(ωt)]. Uniformity makes spatial truncation zero
  even with nonlinear friction. Use 16 independent starting phases
  t = 0, 2, …, 30 s at every h = 2, 1, 0.5, 0.25, 0.125 s.
  Require the finest maximum errors to agree within 1% with the leading
  time defects above using the continuous sinusoidal maxima.
* At every sampled port state, require the implicit weight in seconds
  (h or dh) strictly above the inverse Courant floor
  ℓ / [2 (√χ − C |q|/(Aρ))]. Record the maximum floor. Identify the
  first smaller dyadic h excluded for each method on the time grid.
  No below-floor sample contributes to an order estimate.
* For every sign, convection setting, equation and stage, take the
  maximum absolute error over all cells and start times per level.
  Require finite positive errors and log₂(coarse/fine) on **every**
  adjacent pair at least 1.8 in space and at least 0.9 for Euler or
  1.8 for either TR-BDF2 stage in time, following the
  [L6 thresholds](../../../plans/plan-noyau-v2-lots.md).
  Report failures without replacing a level or changing a threshold.
