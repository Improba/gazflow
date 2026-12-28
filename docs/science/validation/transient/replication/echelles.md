# Normalization hypothesis

The direct computation of the sum of injections and cell-level variations with `math.fsum` on outputs at 5 × 10⁻¹⁶ leaves a discrepancy of 3.21 × 10⁻⁸ kg at 16 h. Test normalization by powers of two to ensure exact conversions between flow rates and pressures in SI units and dimensionless unknowns for the normal numbers of the benchmark. Take the smallest power of two greater than or equal to each scale. Reapply without further changes the three levels of precision and the sixteen points. The thresholds on physical quantities remain unchanged. A success does not generalize this result to real networks or other gas laws.

## Diagnosis on sums

For the strict hourly variant at 2 112 pipes, the worst time step occurs at 16 h. To reproduce the diagnosis, record for each observed state the 4 224 variation terms and the 4 224 nodal injections before summation. These terms originate from [inventory variation](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs) and [mass at boundaries](../../../../../back/crates/gazflow-core/src/transient/study.rs). There is no fuel. Preserve signs and traversal order.

```text
dᵢ = (0,5 A) Δx [(ρ₀ − ρ₀ ancien) + (ρ₁ − ρ₁ ancien)]
e = somme(dᵢ) − 3 600 somme(qⱼ)
```

Left-to-right binary64 reduction exactly recovers the two totals from the solver at the 24 time points. By replacing the two sums with `math.fsum` on the same terms, the maximum defect drops from 1.345 × 10⁻⁸ to 3.210 × 10⁻⁸ kg. The signed sum of defects increases from 6.618 × 10⁻⁸ to 1.206 × 10⁻⁷ kg. The maximum mass at boundary deviation relative to the analytical ramp then amounts to 2.701 × 10⁻⁸ kg. The error on the individual terms remains. In this specific case, the rounding of the ordinary sum partially compensates for it.

## Scaling change experiment

On a copy of the solver, in `System::prepare_reusing_layout` of the [assembly module](../../../../../back/crates/gazflow-core/src/assembly/system.rs), insert the following block after the calculation of `flow_ref` and before the checks of the two scales. Reapply the three [recipe commands](README.md). The transformation below is limited to positive normal numbers.

```rust
let up = |x: f64| if transient_setup.is_some() && x.is_normal() && x.is_sign_positive() {
    let b = x.to_bits();
    f64::from_bits(((b - 1) | ((1_u64 << 52) - 1)) + 1)
} else { x };
let (pressure_ref, flow_ref) = (up(pressure_ref), up(flow_ref));
```

| Tolerance | Cases accepted before | With powers of two | Worst step at 4,224 nodes over 24 h after modification (kg) |
|---|---:|---:|---:|
| 10⁻¹⁴ | 14/16 | 8/16 | 2.783 × 10⁻⁷ |
| 10⁻¹⁵ | 14/16 | 14/16 | 1.301 × 10⁻⁸ |
| 5 × 10⁻¹⁶ | 14/16 | 14/16 | 1.301 × 10⁻⁸ |

Modifying the scales also changes the normalized residuals that govern Newton’s termination. Results degrade at the first setting and the per-step balance remains above 10⁻⁸ kg at the other two. This variant is therefore rejected. The [16 h record](bilan-16h.md) distinguishes boundary flow deviations, local residuals, and rounding errors from reductions.
