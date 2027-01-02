//! Muzny, Huber and Kazakov (2013), DOI 10.1021/je301273j,
//! with the 2022 erratum, DOI 10.1021/acs.jced.2c00523.

use super::{Component, Composition, Temperature, TransportError, checked_viscosity};

/// Experimental dynamic viscosity in Pa·s for pure normal hydrogen.
///
/// Supply an absolute temperature of 200 to 400 K and the consistent EOS
/// mass density in (0, 25] kg/m³. The caller must ensure normal spin
/// composition and pressure within the source range (up to 200 MPa).
/// GazFlow has no separate spin-isomer fractions or pressure input here.
///
/// Returns an error for any blend, invalid density or state outside this
/// gas range. This opt-in calculation leaves the automatic selector unchanged.
pub fn muzny_normal_hydrogen(
    temperature: Temperature,
    density_kg_m3: f64,
    composition: &Composition,
) -> Result<f64, TransportError> {
    if *composition != Composition::pure(Component::Hydrogen) {
        return Err(TransportError::NormalHydrogenRequired);
    }
    if !density_kg_m3.is_finite() || density_kg_m3 <= 0.0 {
        return Err(TransportError::InvalidDensity);
    }
    let temperature_k = temperature.kelvin();
    if !(200.0..=400.0).contains(&temperature_k) || density_kg_m3 > 25.0 {
        return Err(TransportError::MuznyOutsideDomain);
    }
    checked_viscosity(1e-6 * viscosity_micro_pa_s(temperature_k, density_kg_m3))
}

fn viscosity_micro_pa_s(temperature_k: f64, density_kg_m3: f64) -> f64 {
    const MASS_G_MOL: f64 = 2.01588;
    const SIGMA_NM: f64 = 0.297;
    // Use the erratum's historical constant to reproduce the reference values.
    const AVOGADRO_MUZNY: f64 = 6.022_137e23;

    // Equations 3 and 4, Table 2. The cross section uses ln(T*).
    let t_star = temperature_k / 30.41;
    let log_cross_section = polynomial(
        t_star.ln(),
        &[0.209630, -0.455274, 0.143602, -0.0335325, 0.00276981],
    );
    let dilute = 0.021357 * (MASS_G_MOL * temperature_k).sqrt()
        / (SIGMA_NM.powi(2) * log_cross_section.exp());

    // Equations 5 to 7, Table 3. B has units m³/mol, so the linear
    // correction needs molar density, unlike the higher orders in Eq. 9.
    let reduced_virial = polynomial(
        t_star.recip(),
        &[-0.1870, 2.4871, 3.7151, -11.0972, 9.0965, -3.8292, 0.5166],
    );
    let virial_m3_mol = reduced_virial * AVOGADRO_MUZNY * (SIGMA_NM * 1e-9).powi(3);
    let density_mol_m3 = density_kg_m3 / (MASS_G_MOL * 1e-3);

    // Equation 9, Table 4. The temperature scale here is the critical
    // temperature. Use the corrected mass-density scale from the erratum.
    let t_r = temperature_k / 33.145;
    let rho_r_squared = (density_kg_m3 / 90.909_090_909).powi(2);
    let exponent = 0.045_633_406_8 * t_r
        + 0.232_797_868 / t_r
        + 0.958_326_120 * rho_r_squared / (0.127_941_189 + t_r)
        + 0.363_576_595 * rho_r_squared.powi(3);
    let higher_orders = 6.434_496_73 * rho_r_squared * exponent.exp();

    dilute * (1.0 + virial_m3_mol * density_mol_m3) + higher_orders
}

fn polynomial(x: f64, coefficients: &[f64]) -> f64 {
    coefficients.iter().rev().fold(0.0, |p, c| p * x + c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muzny_erratum_reference_values() {
        for (density, reference, tolerance) in [
            (0.0, 1.9772, 0.00005),
            (50.0, 5.9905, 0.00005),
            (100.0, 49.034, 0.0005),
        ] {
            let actual = viscosity_micro_pa_s(40.0, density);
            assert!(
                (actual - reference).abs() <= tolerance,
                "{density}: {actual}"
            );
        }
    }
}
