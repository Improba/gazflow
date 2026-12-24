//! Upper tail of the chi-square law for the global goodness-of-fit test.
//!
//! `P(χ²_ν > x) = Q(ν/2, x/2)`, the regularized upper incomplete gamma function,
//! evaluated by its series below `a + 1` and by Lentz's continued fraction above
//! (Press et al., *Numerical Recipes*, 3rd ed., § 6.2).

const ITERATIONS: usize = 500;
const RELATIVE_TOLERANCE: f64 = 1e-15;

/// Natural logarithm of Γ(x) for x > 0 (Lanczos, g = 7, nine coefficients).
fn ln_gamma(x: f64) -> f64 {
    const COEFFICIENTS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        // Reflection formula.
        let pi = std::f64::consts::PI;
        return (pi / (pi * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let series = COEFFICIENTS[1..]
        .iter()
        .enumerate()
        .fold(COEFFICIENTS[0], |sum, (i, c)| {
            sum + c / (x + i as f64 + 1.0)
        });
    let t = x + 7.5;
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + series.ln()
}

/// Regularized upper incomplete gamma function Q(a, x), a > 0, x ≥ 0.
fn upper_regularized_gamma(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    let prefactor = (-x + a * x.ln() - ln_gamma(a)).exp();
    if x < a + 1.0 {
        let (mut term, mut sum, mut denominator) = (1.0 / a, 1.0 / a, a);
        for _ in 0..ITERATIONS {
            denominator += 1.0;
            term *= x / denominator;
            sum += term;
            if term.abs() < sum.abs() * RELATIVE_TOLERANCE {
                break;
            }
        }
        (1.0 - sum * prefactor).clamp(0.0, 1.0)
    } else {
        const TINY: f64 = 1e-300;
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / TINY;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..=ITERATIONS {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < TINY {
                d = TINY;
            }
            c = b + an / c;
            if c.abs() < TINY {
                c = TINY;
            }
            d = 1.0 / d;
            let delta = d * c;
            h *= delta;
            if (delta - 1.0).abs() < RELATIVE_TOLERANCE {
                break;
            }
        }
        (prefactor * h).clamp(0.0, 1.0)
    }
}

/// Probability that a chi-square variable with `degrees_of_freedom` exceeds `statistic`.
pub(super) fn survival(statistic: f64, degrees_of_freedom: f64) -> f64 {
    upper_regularized_gamma(0.5 * degrees_of_freedom, 0.5 * statistic.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::survival;

    #[test]
    fn tabulated_quantiles() {
        // NIST/SEMATECH e-Handbook § 1.3.6.7.4, upper critical values.
        for (nu, x, p) in [
            (1.0, 3.841_458_820_694_124, 0.05),
            (4.0, 13.276_704_135_987_622, 0.01),
            (10.0, 18.307_038_053_275_146, 0.05),
            (30.0, 50.892_181_311_517_57, 0.01),
        ] {
            assert!((survival(x, nu) - p).abs() < 1e-10, "{nu} {x}");
        }
        // Two degrees of freedom: exact exponential tail.
        for x in [0.1_f64, 1.0, 7.5, 40.0] {
            assert!((survival(x, 2.0) - (-x / 2.0).exp()).abs() < 1e-14);
        }
        assert_eq!(survival(0.0, 3.0), 1.0);
    }
}
