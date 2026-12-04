//! Façade historique à cinq constituants pour GERG-2008 et ISO 6976.

use gazflow_core::gas::calorific::{
    CombustionTemperature, MeteringTemperature, VolumeValues, calculate,
};
use gazflow_core::gas::composition::{Component, Composition, CompositionError, Preset};
use gazflow_core::gas::eos::{EosError, EosState};
use gazflow_core::gas::transport::ViscosityModel;
use gazflow_core::units::Temperature;
use serde::{Deserialize, Deserializer, Serialize};

/// Température par défaut (isotherme) utilisée par le MVP [K] (15 °C).
pub const DEFAULT_GAS_TEMPERATURE_K: f64 = 288.15;

/// Conditions du débit volumique de référence historique (15 °C).
pub const STANDARD_PRESSURE_BAR: f64 = 1.013_25;
pub const STANDARD_TEMPERATURE_K: f64 = 288.15; // 15 °C

const UNIVERSAL_GAS_CONSTANT: f64 = 8.314_462_618; // J/(mol·K)
const MOLAR_MASS_AIR_KG_PER_MOL: f64 = 0.028_964_7; // ISO 6976

// Constantes des anciennes fonctions de comparaison Papay.
const LEGACY_CRITICAL_PRESSURE_BAR: f64 = 46.0;
const LEGACY_CRITICAL_TEMPERATURE_K: f64 = 190.6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasComponent {
    pub molar_mass_kg_per_mol: f64,
    pub critical_pressure_bar: f64,
    pub critical_temperature_k: f64,
    /// PCS volumique de référence [MJ/Nm³] à 0 °C, 101,325 kPa (ISO 6976, composants combustibles).
    pub pcs_mj_per_nm3: f64,
    /// PCI volumique inférieur de référence [MJ/Nm³] (ISO 6976, composants combustibles).
    pub pci_mj_per_nm3: f64,
}

impl GasComponent {
    const CH4: Self = Self {
        molar_mass_kg_per_mol: 0.016_04,
        critical_pressure_bar: LEGACY_CRITICAL_PRESSURE_BAR,
        critical_temperature_k: LEGACY_CRITICAL_TEMPERATURE_K,
        pcs_mj_per_nm3: 39.82,
        pci_mj_per_nm3: 35.81,
    };
    const C2H6: Self = Self {
        molar_mass_kg_per_mol: 0.030_07,
        critical_pressure_bar: 48.72,
        critical_temperature_k: 305.32,
        pcs_mj_per_nm3: 68.4,
        pci_mj_per_nm3: 62.90,
    };
    const CO2: Self = Self {
        molar_mass_kg_per_mol: 0.044_01,
        critical_pressure_bar: 73.77,
        critical_temperature_k: 304.13,
        pcs_mj_per_nm3: 0.0,
        pci_mj_per_nm3: 0.0,
    };
    const N2: Self = Self {
        molar_mass_kg_per_mol: 0.028_01,
        critical_pressure_bar: 33.96,
        critical_temperature_k: 126.20,
        pcs_mj_per_nm3: 0.0,
        pci_mj_per_nm3: 0.0,
    };
    const H2: Self = Self {
        molar_mass_kg_per_mol: 0.002_016,
        critical_pressure_bar: 12.96,
        critical_temperature_k: 33.19,
        pcs_mj_per_nm3: 12.74,
        pci_mj_per_nm3: 10.76,
    };
}

/// Fractions molaires normalisées (Σ = 1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GasComposition {
    pub ch4: f64,
    pub c2h6: f64,
    pub co2: f64,
    pub n2: f64,
    pub h2: f64,
}

#[derive(Deserialize)]
#[serde(remote = "GasComposition", deny_unknown_fields)]
struct GasCompositionFields {
    ch4: f64,
    c2h6: f64,
    co2: f64,
    n2: f64,
    h2: f64,
}

impl<'de> Deserialize<'de> for GasComposition {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let gas = GasCompositionFields::deserialize(deserializer)?;
        gas.validate().map_err(serde::de::Error::custom)?;
        Ok(gas)
    }
}

impl Default for GasComposition {
    fn default() -> Self {
        Self::g20_nominal()
    }
}

impl GasComposition {
    /// Méthane pur, gaz de référence G20 de l'EN 437.
    pub fn pure_ch4() -> Self {
        Self::from_five_component_preset(Preset::MethanePur)
    }

    /// Gaz de référence G20 de l'EN 437.
    pub fn g20_nominal() -> Self {
        Self::pure_ch4()
    }

    /// Gaz de référence G25 de l'EN 437.
    pub fn g25() -> Self {
        Self::from_five_component_preset(Preset::G25)
    }

    /// Alias historique du préréglage par défaut.
    pub fn typical_distribution() -> Self {
        Self::g20_nominal()
    }

    fn from_five_component_preset(preset: Preset) -> Self {
        let composition = preset.composition();
        Self {
            ch4: composition.fraction(Component::Methane),
            c2h6: composition.fraction(Component::Ethane),
            co2: composition.fraction(Component::CarbonDioxide),
            n2: composition.fraction(Component::Nitrogen),
            h2: composition.fraction(Component::Hydrogen),
        }
    }

    /// Vérifie les fractions sans les renormaliser.
    pub fn validate(&self) -> Result<(), CompositionError> {
        self.checked_composition().map(|_| ())
    }

    pub(super) fn checked_composition(&self) -> Result<Composition, CompositionError> {
        Composition::from_components([
            (Component::Methane, self.ch4),
            (Component::Ethane, self.c2h6),
            (Component::CarbonDioxide, self.co2),
            (Component::Nitrogen, self.n2),
            (Component::Hydrogen, self.h2),
        ])
    }

    /// Convertit explicitement des parts non négatives en fractions molaires.
    /// Les entrées invalides sont conservées pour que leur validation les rejette.
    pub fn normalize(self) -> Self {
        let parts = [self.ch4, self.c2h6, self.co2, self.n2, self.h2];
        let sum: f64 = parts.iter().sum();
        if !sum.is_finite() || sum <= 0.0 || parts.iter().any(|&part| part < 0.0) {
            return self;
        }
        Self {
            ch4: parts[0] / sum,
            c2h6: parts[1] / sum,
            co2: parts[2] / sum,
            n2: parts[3] / sum,
            h2: parts[4] / sum,
        }
    }

    fn fractions(&self) -> [(GasComponent, f64); 5] {
        [
            (GasComponent::CH4, self.ch4),
            (GasComponent::C2H6, self.c2h6),
            (GasComponent::CO2, self.co2),
            (GasComponent::N2, self.n2),
            (GasComponent::H2, self.h2),
        ]
    }

    /// Masse molaire du mélange [kg/mol] (moyenne molaire).
    pub fn molar_mass_kg_per_mol(&self) -> f64 {
        self.checked_composition()
            .map_or(f64::NAN, |composition| composition.molar_mass_kg_mol())
    }

    /// Pression critique pseudo [bar] (Kay, moyenne molaire — couplage Papay standard).
    pub fn pseudo_critical_pressure_bar(&self) -> f64 {
        self.fractions()
            .iter()
            .map(|(c, y)| y * c.critical_pressure_bar)
            .sum::<f64>()
            .max(1e-6)
    }

    /// Température critique pseudo [K] (Kay, moyenne molaire).
    pub fn pseudo_critical_temperature_k(&self) -> f64 {
        self.fractions()
            .iter()
            .map(|(c, y)| y * c.critical_temperature_k)
            .sum::<f64>()
            .max(1e-6)
    }

    /// Équation d'état appliquée par le solveur historique.
    pub fn effective_eos(&self) -> super::eos::EosModel {
        super::eos::EosModel::Gerg2008
    }

    pub(super) fn eos_state(
        &self,
        pressure_bar: f64,
        temperature_k: f64,
    ) -> Result<EosState, EosError> {
        super::eos::gerg::evaluate(*self, pressure_bar, temperature_k)
    }

    /// Facteur Z de GERG-2008. Une évaluation invalide renvoie NaN.
    pub fn compressibility(&self, pressure_bar: f64, temperature_k: f64) -> f64 {
        self.eos_state(pressure_bar, temperature_k)
            .map_or(f64::NAN, |state| state.values.compressibility)
    }

    /// Facteur de compressibilité Z (Papay, pseudo-Pr/Tr).
    pub fn compressibility_papay(&self, pressure_bar: f64, temperature_k: f64) -> f64 {
        compressibility_factor_papay_for_criticals(
            pressure_bar,
            temperature_k,
            self.pseudo_critical_pressure_bar(),
            self.pseudo_critical_temperature_k(),
        )
    }

    /// Avertissements calculables à partir de la seule composition.
    pub fn physics_warnings(&self) -> Vec<String> {
        match self.checked_composition() {
            Err(error) => vec![error.to_string()],
            Ok(_) if self.calorific_volume(MeteringTemperature::C0).is_none() => {
                vec!["Propriétés volumiques hors du domaine ISO 6976 (Z ≤ 0,9).".to_string()]
            }
            Ok(_) => Vec::new(),
        }
    }

    /// Densité GERG-2008 [kg/m³] à P absolue [bar], T [K].
    /// Une évaluation invalide renvoie NaN.
    pub fn density_kg_per_m3(&self, pressure_bar: f64, temperature_k: f64) -> f64 {
        self.eos_state(pressure_bar, temperature_k)
            .map_or(f64::NAN, |state| state.values.density_kg_m3)
    }

    fn calorific_volume(&self, metering: MeteringTemperature) -> Option<VolumeValues> {
        let composition = self.checked_composition().ok()?;
        calculate(&composition, CombustionTemperature::C0, metering).volume
    }

    /// PCS volumique ISO 6976 [MJ/Nm³] (combustion et comptage à 0 °C).
    pub fn pcs_mj_per_nm3(&self) -> f64 {
        self.calorific_volume(MeteringTemperature::C0)
            .map_or(f64::NAN, |gas| gas.gross_j_m3 / 1e6)
    }

    /// PCI volumique ISO 6976 [MJ/Nm³] (combustion et comptage à 0 °C).
    pub fn pci_mj_per_nm3(&self) -> f64 {
        self.calorific_volume(MeteringTemperature::C0)
            .map_or(f64::NAN, |gas| gas.net_j_m3 / 1e6)
    }

    /// Densité relative ISO 6976 à 15 °C et 1,01325 bar.
    pub fn relative_density_at_standard(&self) -> f64 {
        self.calorific_volume(MeteringTemperature::C15)
            .map_or(f64::NAN, |gas| gas.relative_density)
    }

    /// Indice de Wobbe supérieur ISO 6976 [MJ/Nm³] (combustion et comptage à 0 °C).
    pub fn wobbe_mj_per_nm3(&self) -> f64 {
        self.calorific_volume(MeteringTemperature::C0)
            .map_or(f64::NAN, |gas| gas.gross_wobbe_j_m3 / 1e6)
    }

    /// Viscosité dynamique [Pa·s] du modèle de transport du noyau à densité GERG-2008.
    pub fn dynamic_viscosity_pa_s(&self, pressure_bar: f64, temperature_k: f64) -> f64 {
        let (Ok(composition), Ok(temperature)) = (
            self.checked_composition(),
            Temperature::from_kelvin(temperature_k),
        ) else {
            return f64::NAN;
        };
        let density = self.density_kg_per_m3(pressure_bar, temperature_k);
        ViscosityModel::from_composition(&composition)
            .evaluate(temperature, density, &composition)
            .unwrap_or(f64::NAN)
    }
}

/// Ancienne interface scalaire Lee-Gonzalez-Eakin [Pa·s] (Lee et al. 1966, SPE-1340-PA).
///
/// μ [cP] = 10⁻⁴ · K · exp(X · ρ^Y) avec ρ [g/cm³], T [°R], M [g/mol].
pub fn lee_gonzalez_eakin_viscosity_pa_s(
    molar_mass_kg_per_mol: f64,
    density_kg_per_m3: f64,
    temperature_k: f64,
) -> f64 {
    if !density_kg_per_m3.is_finite() {
        return f64::NAN;
    }
    let m_g_mol = (molar_mass_kg_per_mol * 1000.0).max(1.0);
    let t_rankine = (temperature_k * 9.0 / 5.0).max(200.0);
    let rho_g_cm3 = density_kg_per_m3 / 1000.0;
    if rho_g_cm3 < 1e-4 {
        // LGE hors domaine (ρ trop faible) : retour à la limite diluée K/(209+19M+T).
        let k = (9.4 + 0.02 * m_g_mol) * t_rankine.powf(1.5) / (209.0 + 19.0 * m_g_mol + t_rankine);
        return ((1e-4 * k) * 1e-3).max(1e-7);
    }
    let rho_g_cm3 = rho_g_cm3.max(1e-6);

    let k = (9.4 + 0.02 * m_g_mol) * t_rankine.powf(1.5) / (209.0 + 19.0 * m_g_mol + t_rankine);
    let x = 3.5 + 986.0 / t_rankine + 0.01 * m_g_mol;
    let y = 2.4 - 0.2 * x;
    let mu_cp = 1e-4 * k * (x * rho_g_cm3.powf(y)).exp();
    (mu_cp * 1e-3).max(1e-7)
}

/// Reynolds pour un tuyau circulaire avec débit **aux conditions normales** (Nm³/s).
///
/// Convention du solveur : Q est en m³/s à 15 °C / 1,01325 bar (voir `SolverResult::flows`).
/// ṁ = ρ_std · Q ⇒ Re = 4 · ρ_std · |Q| / (π · D · μ).
pub fn reynolds_from_standard_flow(
    standard_density_kg_per_m3: f64,
    flow_m3s_at_standard: f64,
    diameter_mm: f64,
    viscosity_pa_s: f64,
) -> f64 {
    let d = (diameter_mm * 1e-3).max(1e-6);
    let mu = viscosity_pa_s.clamp(1e-7, f64::INFINITY);
    let rho_std = standard_density_kg_per_m3.clamp(1e-6, f64::INFINITY);
    4.0 * rho_std * flow_m3s_at_standard.abs() / (std::f64::consts::PI * d * mu)
}

/// Densité de l'air sec à 15 °C, 1,01325 bar [kg/m³] (gaz parfait — référence EN 437).
#[allow(dead_code)]
pub fn air_density_kg_per_m3_at_standard() -> f64 {
    let p_pa = STANDARD_PRESSURE_BAR * 1e5;
    p_pa * MOLAR_MASS_AIR_KG_PER_MOL / (UNIVERSAL_GAS_CONSTANT * STANDARD_TEMPERATURE_K)
}

fn compressibility_factor_papay_for_criticals(
    pressure_bar: f64,
    temperature_k: f64,
    critical_pressure_bar: f64,
    critical_temperature_k: f64,
) -> f64 {
    let pr = pressure_bar.max(0.0) / critical_pressure_bar.max(1e-6);
    let tr = (temperature_k / critical_temperature_k.max(1e-6)).max(0.1);
    let z = 1.0 - 3.52 * pr / 10_f64.powf(0.9813 * tr) + 0.274 * pr * pr / 10_f64.powf(0.8157 * tr);
    z.clamp(0.2, 1.5)
}

/// Facteur Z Papay — CH₄ pur (API historique MVP).
pub fn compressibility_factor_papay(pressure_bar: f64, temperature_k: f64) -> f64 {
    GasComposition::pure_ch4().compressibility_papay(pressure_bar, temperature_k)
}

/// Densité CH₄ pur (API historique MVP).
pub fn gas_density_kg_per_m3(pressure_bar: f64, temperature_k: f64) -> f64 {
    gas_density_kg_per_m3_with_composition(pressure_bar, temperature_k, &GasComposition::pure_ch4())
}

/// Densité avec composition explicite.
pub fn gas_density_kg_per_m3_with_composition(
    pressure_bar: f64,
    temperature_k: f64,
    composition: &GasComposition,
) -> f64 {
    composition.density_kg_per_m3(pressure_bar, temperature_k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gas_composition_pure_ch4_matches_legacy() {
        let comp = GasComposition::pure_ch4();
        assert!((comp.molar_mass_kg_per_mol() - 0.016_042_46).abs() < 1e-9);
        assert!((comp.pseudo_critical_pressure_bar() - LEGACY_CRITICAL_PRESSURE_BAR).abs() < 1e-9);
        assert!(
            (comp.pseudo_critical_temperature_k() - LEGACY_CRITICAL_TEMPERATURE_K).abs() < 1e-9
        );

        let z_legacy = compressibility_factor_papay(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let z_comp = comp.compressibility_papay(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!((z_legacy - z_comp).abs() < 1e-12);

        let rho_legacy = gas_density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let rho_comp = comp.density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!((rho_legacy - rho_comp).abs() < 1e-9);
    }

    #[test]
    fn test_h2_blend_reduces_density() {
        let pure = GasComposition::pure_ch4();
        let with_h2 = GasComposition {
            ch4: 0.80,
            h2: 0.20,
            ..GasComposition::pure_ch4()
        }
        .normalize();

        let rho_pure = pure.density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let rho_blend = with_h2.density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(
            rho_blend < rho_pure,
            "20 % H₂ doit réduire la densité: pure={rho_pure}, blend={rho_blend}"
        );
    }

    #[test]
    fn test_h2_blend_reduces_pcs() {
        let pure = GasComposition::pure_ch4();
        let with_h2 = GasComposition {
            ch4: 0.80,
            h2: 0.20,
            ..GasComposition::pure_ch4()
        }
        .normalize();

        assert!(
            with_h2.pcs_mj_per_nm3() < pure.pcs_mj_per_nm3(),
            "20 % H₂ doit réduire le PCS"
        );
        let expected = pure.pcs_mj_per_nm3();
        assert!(with_h2.pcs_mj_per_nm3() > 0.8 * expected);
    }

    #[test]
    fn test_papay_h2_blend_z_stays_physical_at_transmission_pressure() {
        let with_h2 = GasComposition {
            ch4: 0.80,
            h2: 0.20,
            ..GasComposition::pure_ch4()
        }
        .normalize();
        let z = with_h2.compressibility_papay(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(
            (0.65..=1.15).contains(&z),
            "Z Papay+Kay à 70 bar pour 20 % H₂ hors bornes physiques: {z}"
        );
    }

    #[test]
    fn test_kay_pseudo_critical_pure_ch4_matches_component() {
        let ch4 = GasComposition::pure_ch4();
        assert!(
            (ch4.pseudo_critical_pressure_bar() - GasComponent::CH4.critical_pressure_bar).abs()
                < 1e-9
        );
        assert!(
            (ch4.pseudo_critical_temperature_k() - GasComponent::CH4.critical_temperature_k).abs()
                < 1e-9
        );
    }

    #[test]
    fn test_kay_pseudo_critical_g20_order_of_magnitude() {
        let g20 = GasComposition::g20_nominal();
        // G20 est le méthane pur, la moyenne de Kay retrouve ses valeurs utilisées en mode explicite.
        assert!(
            (44.0..=48.0).contains(&g20.pseudo_critical_pressure_bar()),
            "Ppc G20 Kay: {}",
            g20.pseudo_critical_pressure_bar()
        );
        assert!(
            (g20.pseudo_critical_temperature_k() - LEGACY_CRITICAL_TEMPERATURE_K).abs() < 1e-9,
            "Tpc G20 Kay: {}",
            g20.pseudo_critical_temperature_k()
        );
    }

    #[test]
    fn test_g20_pci_matches_en437_order_of_magnitude() {
        let g20 = GasComposition::g20_nominal();
        let pci = g20.pci_mj_per_nm3();
        assert!(
            (34.5..=37.5).contains(&pci),
            "PCI G20 hors plage EN 437: {pci}"
        );
        assert!(pci < g20.pcs_mj_per_nm3());
    }

    #[test]
    fn test_g20_pcs_matches_en437_order_of_magnitude() {
        let g20 = GasComposition::g20_nominal();
        let pcs = g20.pcs_mj_per_nm3();
        // EN 437 / GRDF gaz de ville : PCS supérieur typ. 38,5–41 MJ/Nm³.
        assert!(
            (38.5..=41.0).contains(&pcs),
            "PCS G20 hors plage EN 437: {pcs}"
        );
    }

    #[test]
    fn test_g20_wobbe_matches_iso6976() {
        let g20 = GasComposition::g20_nominal();
        let gas = Preset::MethanePur.composition();
        let volume = calculate(&gas, CombustionTemperature::C0, MeteringTemperature::C0)
            .volume
            .expect("G20 meets the volumetric criterion");
        assert!((volume.gross_wobbe_j_m3 / 1e6 - g20.wobbe_mj_per_nm3()).abs() < 1e-9);
        assert!(g20.wobbe_mj_per_nm3() > 53.0);
    }

    #[test]
    fn test_wobbe_uses_iso6976_relative_density_at_metering_conditions() {
        let methane = Preset::MethanePur.composition();
        let reference = calculate(
            &methane,
            CombustionTemperature::C0,
            MeteringTemperature::C15,
        )
        .volume
        .expect("methane meets the volumetric criterion");
        assert!(
            (GasComposition::g20_nominal().relative_density_at_standard()
                - reference.relative_density)
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn test_papay_z_reasonable_at_nominal_conditions() {
        let z = compressibility_factor_papay(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(
            (0.7..=1.1).contains(&z),
            "expected Papay Z in realistic range, got {z}"
        );
    }

    #[test]
    fn test_density_increases_with_pressure() {
        let rho_low = gas_density_kg_per_m3(30.0, DEFAULT_GAS_TEMPERATURE_K);
        let rho_high = gas_density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(
            rho_high > rho_low,
            "density should increase with pressure: rho70={rho_high}, rho30={rho_low}"
        );
    }

    #[test]
    fn test_density_nominal_order_of_magnitude() {
        let rho = gas_density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(
            (30.0..=80.0).contains(&rho),
            "unexpected nominal density: {rho}"
        );
    }

    #[test]
    fn test_h2_fraction_monotonically_reduces_pcs_and_density() {
        let mut prev_pcs = f64::MAX;
        let mut prev_rho = f64::MAX;
        for h2_pct in [0.0, 0.05, 0.10, 0.15, 0.20] {
            let comp = GasComposition {
                ch4: 1.0 - h2_pct,
                h2: h2_pct,
                ..GasComposition::pure_ch4()
            }
            .normalize();
            let pcs = comp.pcs_mj_per_nm3();
            let rho = comp.density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K);
            assert!(pcs < prev_pcs, "PCS must decrease with H₂ at {h2_pct}");
            assert!(rho < prev_rho, "density must decrease with H₂ at {h2_pct}");
            prev_pcs = pcs;
            prev_rho = rho;
        }
    }

    #[test]
    fn test_composition_normalize_recovers_from_raw_fractions() {
        let raw = GasComposition {
            ch4: 8.0,
            c2h6: 1.0,
            co2: 0.5,
            n2: 0.5,
            h2: 0.0,
        }
        .normalize();
        let sum = raw.ch4 + raw.c2h6 + raw.co2 + raw.n2 + raw.h2;
        assert!((sum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_dynamic_viscosity_lee_gonzalez() {
        let ch4 = GasComposition::pure_ch4();
        let mu = ch4.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K);
        // CH4 à 70 bar, 15 °C : ~1.1e-5 Pa·s (ordre de grandeur pipeline)
        assert!(
            (0.8e-5..=2.5e-5).contains(&mu),
            "viscosité CH4 hors plage attendue: {mu}"
        );
        let g20 = GasComposition::g20_nominal();
        let mu_g20 = g20.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K);
        assert!(mu_g20 > 0.0);
    }

    #[test]
    fn test_hydrogen_viscosity_uses_core_transport_model() {
        let h20 = composition_with_h2(0.20);
        let reference = ViscosityModel::LennardJones
            .evaluate(
                Temperature::from_kelvin(DEFAULT_GAS_TEMPERATURE_K).unwrap(),
                h20.density_kg_per_m3(70.0, DEFAULT_GAS_TEMPERATURE_K),
                &Preset::H20.composition(),
            )
            .expect("core transport at test conditions");
        assert_eq!(
            h20.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K),
            reference
        );
        assert!(
            h20.dynamic_viscosity_pa_s(701.0, DEFAULT_GAS_TEMPERATURE_K)
                .is_nan()
        );
    }

    #[test]
    fn test_dynamic_reynolds_varies_with_flow() {
        let g20 = GasComposition::g20_nominal();
        let rho_std = g20.density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
        let mu = g20.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let d_mm = 500.0;
        let re_low = reynolds_from_standard_flow(rho_std, 1.0, d_mm, mu);
        let re_high = reynolds_from_standard_flow(rho_std, 10.0, d_mm, mu);
        assert!(re_high > re_low);
        // Q=1 Nm³/s, DN500, G20 : Re ~ 10⁵ (turbulent), pas 10⁷.
        assert!(
            (5e4..=5e6).contains(&re_low),
            "Re G20 DN500 Q=1 Nm³/s: {re_low}"
        );
    }

    #[test]
    fn test_presets_match_contract_json() {
        let raw = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../docs/contracts/gas-presets.json"
        ));
        let presets: serde_json::Value = serde_json::from_str(raw).expect("parse gas-presets.json");
        for (name, gas) in [
            ("g20_nominal", GasComposition::g20_nominal()),
            ("pure_ch4", GasComposition::pure_ch4()),
            ("g25", GasComposition::g25()),
        ] {
            let contract = serde_json::from_value::<GasComposition>(presets[name].clone())
                .expect("valid five-component contract");
            assert_eq!(gas, contract, "{name}");
        }
        let fields = [
            ("ch4", Component::Methane),
            ("n2", Component::Nitrogen),
            ("co2", Component::CarbonDioxide),
            ("c2h6", Component::Ethane),
            ("propane", Component::Propane),
            ("n_butane", Component::NButane),
            ("isobutane", Component::Isobutane),
            ("n_pentane", Component::NPentane),
            ("isopentane", Component::Isopentane),
            ("n_hexane", Component::NHexane),
        ];
        for (name, preset) in [("gaz_h", Preset::GazH), ("gaz_b", Preset::GazB)] {
            let contract = presets[name].as_object().expect("gas recipe");
            let parts = contract.iter().map(|(key, value)| {
                let (_, component) = fields
                    .iter()
                    .find(|(field, _)| *field == key)
                    .expect("named core component");
                (*component, value.as_f64().expect("mole fraction"))
            });
            let core = preset.composition();
            let from_contract = Composition::from_components(parts).expect("complete recipe");
            for component in Component::ALL {
                assert!(
                    (core.fraction(component) - from_contract.fraction(component)).abs() < 1e-15,
                    "{name}: {component:?}"
                );
            }
        }
    }

    #[test]
    fn test_h2_blend_reduces_re_at_same_normal_flow() {
        let ch4 = GasComposition::pure_ch4();
        let h2_mix = GasComposition {
            ch4: 0.80,
            h2: 0.20,
            ..GasComposition::pure_ch4()
        }
        .normalize();
        let rho_ch4 = ch4.density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
        let rho_h2 = h2_mix.density_kg_per_m3(STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K);
        let mu_ch4 = ch4.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let mu_h2 = h2_mix.dynamic_viscosity_pa_s(70.0, DEFAULT_GAS_TEMPERATURE_K);
        let q = 5.0;
        let d_mm = 600.0;
        let re_ch4 = reynolds_from_standard_flow(rho_ch4, q, d_mm, mu_ch4);
        let re_h2 = reynolds_from_standard_flow(rho_h2, q, d_mm, mu_h2);
        assert!(
            re_h2 < re_ch4,
            "20 % H₂ : Re(Nm³/s) plus bas à Q constant (ρ_std↓ domine μ↓): Re_CH4={re_ch4}, Re_H2={re_h2}"
        );
        assert!(
            re_ch4 > 1e5 && re_h2 > 1e5,
            "régime turbulent maintenu pour les deux mélanges"
        );
    }

    #[test]
    fn test_effective_eos_is_gerg_for_all_hydrogen_fractions() {
        for h2 in [0.0, 0.15, 0.2, 0.25, 0.5, 1.0] {
            let blend = composition_with_h2(h2);
            assert_eq!(blend.effective_eos(), super::super::eos::EosModel::Gerg2008);
            assert!(blend.physics_warnings().is_empty());
        }
    }

    #[test]
    fn test_invalid_composition_serde_or_eos_reports_failure() {
        let json = r#"{"ch4":0.99,"c2h6":0,"co2":0,"n2":0,"h2":0}"#;
        assert!(serde_json::from_str::<GasComposition>(json).is_err());
        let invalid = GasComposition {
            ch4: 0.99,
            ..GasComposition::pure_ch4()
        };
        assert!(
            invalid
                .compressibility(70.0, DEFAULT_GAS_TEMPERATURE_K)
                .is_nan()
        );
        assert!(
            GasComposition::pure_ch4()
                .density_kg_per_m3(701.0, 288.15)
                .is_nan()
        );
    }

    #[test]
    fn test_gas_composition_serde_roundtrip() {
        let comp = GasComposition::g20_nominal();
        let json = serde_json::to_string(&comp).expect("serialize");
        let back: GasComposition = serde_json::from_str(&json).expect("deserialize");
        assert!((back.ch4 - comp.ch4).abs() < 1e-12);
        assert!((back.h2 - comp.h2).abs() < 1e-12);
    }

    fn composition_with_h2(h2: f64) -> GasComposition {
        GasComposition {
            ch4: 1.0 - h2,
            h2,
            ..GasComposition::pure_ch4()
        }
        .normalize()
    }

    /// Continuité de ρ(H₂) sur toute la gamme, y compris les anciens seuils.
    #[test]
    fn test_eos_hydrogen_density_is_differentiable_at_former_thresholds() {
        let step = 1e-5;
        for pressure in [30.0, 70.0] {
            let density =
                |h2| composition_with_h2(h2).density_kg_per_m3(pressure, DEFAULT_GAS_TEMPERATURE_K);
            for i in 1..100 {
                let h2 = f64::from(i) / 100.0;
                let left = (density(h2) - density(h2 - step)) / step;
                let right = (density(h2 + step) - density(h2)) / step;
                assert!((left - right).abs() < 1e-3, "P={pressure} bar, H₂={h2}");
            }
        }
    }

    /// T5b : facteur Z Papay+Kay borné dans [0.2, 1.5] sur grille P×H₂.
    #[test]
    fn test_eos_z_clamp_on_pressure_h2_grid() {
        for p_bar in [1.0, 10.0, 30.0, 70.0, 100.0] {
            for h2_pct in [0.0, 0.05, 0.10, 0.15, 0.20, 0.25, 0.30] {
                let comp = composition_with_h2(h2_pct);
                let z = comp.compressibility_papay(p_bar, DEFAULT_GAS_TEMPERATURE_K);
                assert!(
                    (0.2..=1.5).contains(&z),
                    "Z out of clamp [0.2, 1.5] at P={p_bar} bar, H₂={h2_pct}: Z={z}"
                );
            }
        }
    }

    /// T5c : monotonie ρ(P) pour CH₄ pur.
    #[test]
    fn test_eos_ch4_density_monotone_in_pressure() {
        let comp = GasComposition::pure_ch4();
        let pressures = [1.0, 10.0, 30.0, 50.0, 70.0, 100.0];
        let mut prev_rho = 0.0;
        for &p in &pressures {
            let rho = comp.density_kg_per_m3(p, DEFAULT_GAS_TEMPERATURE_K);
            assert!(
                rho > prev_rho,
                "CH₄ density must increase with pressure: P={p} bar, ρ={rho}, prev={prev_rho}"
            );
            prev_rho = rho;
        }
    }
}
