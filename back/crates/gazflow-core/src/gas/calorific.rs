//! Calorific values at reference conditions, ISO 6976:2016.
//! The numerical data and the control examples are from the
//! [ISO Annex D companion workbook](https://standards.iso.org/iso/6976/).
use serde::{Deserialize, Serialize};

use super::composition::{COMPONENT_COUNT, Composition};

/// ISO reference temperatures for the enthalpy of combustion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CombustionTemperature {
    C0,
    C15,
    F60,
    C20,
    C25,
}

/// ISO reference temperatures for the volume at 101.325 kPa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeteringTemperature {
    C0,
    C15,
    F60,
    C20,
}

#[derive(Debug, Clone, Copy)]
pub struct CalorificValues {
    pub gross_j_mol: f64,
    pub net_j_mol: f64,
    pub gross_j_kg: f64,
    pub net_j_kg: f64,
    pub compression_factor: f64,
    /// ISO 6976 restricts the volumetric method to Z > 0.9 at reference conditions.
    pub volume: Option<VolumeValues>,
}

#[derive(Debug, Clone, Copy)]
pub struct VolumeValues {
    pub density_kg_m3: f64,
    pub relative_density: f64,
    pub gross_j_m3: f64,
    pub net_j_m3: f64,
    pub gross_wobbe_j_m3: f64,
    pub net_wobbe_j_m3: f64,
}

#[derive(Clone, Copy)]
struct Constituent {
    molar_mass_g_mol: f64,
    hydrogen_atoms: f64,
    summation_factor: [f64; 4],
    gross_kj_mol: [f64; 5],
}

// ISO 6976:2016, Annex D workbook, Auxilary data C10:C13 and A20:D24.
// The gas constant and air properties belong to this edition of the calculation.
const R_J_MOL_K: f64 = 8.3144621;
pub(crate) const REFERENCE_PA: f64 = 101_325.0;
const AIR_MOLAR_MASS_G_MOL: f64 = 28.96546;
const AIR_Z: [f64; 4] = [0.999419, 0.999595, 0.999601, 0.999645];
const WATER_LATENT_KJ_MOL: [f64; 5] = [45.064, 44.431, 44.408, 44.222, 44.013];
const METER_K: [f64; 4] = [273.15, 288.15, 273.15 + 15.0 + 5.0 / 9.0, 293.15];

pub fn calculate(
    composition: &Composition,
    burn: CombustionTemperature,
    meter: MeteringTemperature,
) -> CalorificValues {
    calculate_mixture(
        composition.fractions().iter().copied().zip(DATA),
        burn,
        meter,
    )
}

fn calculate_mixture(
    parts: impl Iterator<Item = (f64, Constituent)>,
    burn: CombustionTemperature,
    meter: MeteringTemperature,
) -> CalorificValues {
    let b = burn as usize;
    let m = meter as usize;
    let mut mass = 0.0;
    let mut hydrogen = 0.0;
    let mut sum_factor = 0.0;
    let mut gross = 0.0;
    for (x, part) in parts {
        mass += x * part.molar_mass_g_mol;
        hydrogen += x * part.hydrogen_atoms;
        sum_factor += x * part.summation_factor[m];
        gross += x * part.gross_kj_mol[b];
    }
    let gross_j_mol = 1e3 * gross;
    let net_j_mol = 1e3 * (gross - 0.5 * hydrogen * WATER_LATENT_KJ_MOL[b]);
    let z = 1.0 - sum_factor * sum_factor;
    let mass_kg_mol = mass / 1e3;
    let volume = (z > 0.9).then(|| {
        let volume_m3_mol = z * R_J_MOL_K * METER_K[m] / REFERENCE_PA;
        let relative_density = mass * AIR_Z[m] / (AIR_MOLAR_MASS_G_MOL * z);
        let gross_j_m3 = gross_j_mol / volume_m3_mol;
        let net_j_m3 = net_j_mol / volume_m3_mol;
        VolumeValues {
            density_kg_m3: mass_kg_mol / volume_m3_mol,
            relative_density,
            gross_j_m3,
            net_j_m3,
            gross_wobbe_j_m3: gross_j_m3 / relative_density.sqrt(),
            net_wobbe_j_m3: net_j_m3 / relative_density.sqrt(),
        }
    });
    CalorificValues {
        gross_j_mol,
        net_j_mol,
        gross_j_kg: gross_j_mol / mass_kg_mol,
        net_j_kg: net_j_mol / mass_kg_mol,
        compression_factor: z,
        volume,
    }
}

// Numerical properties from ISO 6976:2016 Tables (D, G, L:O and R:V in the companion).
// GERG-2008 order. Noncombustible species have zero calorific value.
const DATA: [Constituent; COMPONENT_COUNT] = [
    Constituent {
        molar_mass_g_mol: 16.04246,
        hydrogen_atoms: 4.0,
        summation_factor: [0.04886, 0.04452, 0.04437, 0.04317],
        gross_kj_mol: [892.92, 891.51, 891.46, 891.05, 890.58],
    }, // methane
    Constituent {
        molar_mass_g_mol: 28.0134,
        hydrogen_atoms: 0.0,
        summation_factor: [0.0214, 0.017, 0.0169, 0.0156],
        gross_kj_mol: [0.0, 0.0, 0.0, 0.0, 0.0],
    }, // nitrogen
    Constituent {
        molar_mass_g_mol: 44.0095,
        hydrogen_atoms: 0.0,
        summation_factor: [0.0821, 0.0752, 0.0749, 0.073],
        gross_kj_mol: [0.0, 0.0, 0.0, 0.0, 0.0],
    }, // carbon dioxide
    Constituent {
        molar_mass_g_mol: 30.06904,
        hydrogen_atoms: 6.0,
        summation_factor: [0.0997, 0.0919, 0.0916, 0.0895],
        gross_kj_mol: [1564.35, 1562.14, 1562.06, 1561.42, 1560.69],
    }, // ethane
    Constituent {
        molar_mass_g_mol: 44.09562,
        hydrogen_atoms: 8.0,
        summation_factor: [0.1465, 0.1344, 0.134, 0.1308],
        gross_kj_mol: [2224.03, 2221.1, 2220.99, 2220.13, 2219.17],
    }, // propane
    Constituent {
        molar_mass_g_mol: 58.1222,
        hydrogen_atoms: 10.0,
        summation_factor: [0.1885, 0.1722, 0.1717, 0.1673],
        gross_kj_mol: [2874.21, 2870.58, 2870.45, 2869.39, 2868.2],
    }, // 2‑methylpropane
    Constituent {
        molar_mass_g_mol: 58.1222,
        hydrogen_atoms: 10.0,
        summation_factor: [0.2022, 0.184, 0.1834, 0.1785],
        gross_kj_mol: [2883.35, 2879.76, 2879.63, 2878.58, 2877.4],
    }, // n‑butane
    Constituent {
        molar_mass_g_mol: 72.14878,
        hydrogen_atoms: 12.0,
        summation_factor: [0.2458, 0.2251, 0.2244, 0.2189],
        gross_kj_mol: [3536.01, 3531.68, 3531.52, 3530.25, 3528.83],
    }, // 2‑methylbutane
    Constituent {
        molar_mass_g_mol: 72.14878,
        hydrogen_atoms: 12.0,
        summation_factor: [0.2586, 0.2361, 0.2354, 0.2295],
        gross_kj_mol: [3542.91, 3538.6, 3538.45, 3537.19, 3535.77],
    }, // n‑pentane
    Constituent {
        molar_mass_g_mol: 86.17536,
        hydrogen_atoms: 14.0,
        summation_factor: [0.3319, 0.3001, 0.299, 0.2907],
        gross_kj_mol: [4203.24, 4198.24, 4198.06, 4196.6, 4194.95],
    }, // n‑hexane
    Constituent {
        molar_mass_g_mol: 100.20194,
        hydrogen_atoms: 16.0,
        summation_factor: [0.4076, 0.3668, 0.3654, 0.3547],
        gross_kj_mol: [4862.88, 4857.18, 4856.98, 4855.31, 4853.43],
    }, // n‑heptane
    Constituent {
        molar_mass_g_mol: 114.22852,
        hydrogen_atoms: 18.0,
        summation_factor: [0.4845, 0.4346, 0.4329, 0.4198],
        gross_kj_mol: [5522.41, 5516.01, 5515.78, 5513.9, 5511.8],
    }, // n‑octane
    Constituent {
        molar_mass_g_mol: 128.2551,
        hydrogen_atoms: 20.0,
        summation_factor: [0.5617, 0.503, 0.501, 0.4856],
        gross_kj_mol: [6182.92, 6175.82, 6175.56, 6173.48, 6171.15],
    }, // n‑nonane
    Constituent {
        molar_mass_g_mol: 142.28168,
        hydrogen_atoms: 22.0,
        summation_factor: [0.6713, 0.5991, 0.5967, 0.5778],
        gross_kj_mol: [6842.69, 6834.9, 6834.62, 6832.33, 6829.77],
    }, // n‑decane
    Constituent {
        molar_mass_g_mol: 2.01588,
        hydrogen_atoms: 2.0,
        summation_factor: [-0.01, -0.01, -0.01, -0.01],
        gross_kj_mol: [286.64, 286.15, 286.13, 285.99, 285.83],
    }, // hydrogen
    Constituent {
        molar_mass_g_mol: 31.9988,
        hydrogen_atoms: 0.0,
        summation_factor: [0.0311, 0.0276, 0.0275, 0.0265],
        gross_kj_mol: [0.0, 0.0, 0.0, 0.0, 0.0],
    }, // oxygen
    Constituent {
        molar_mass_g_mol: 28.0101,
        hydrogen_atoms: 0.0,
        summation_factor: [0.0258, 0.0217, 0.0215, 0.0203],
        gross_kj_mol: [282.8, 282.91, 282.91, 282.95, 282.98],
    }, // carbon monoxide
    Constituent {
        molar_mass_g_mol: 18.01528,
        hydrogen_atoms: 2.0,
        summation_factor: [0.3093, 0.2562, 0.2546, 0.2419],
        gross_kj_mol: [45.064, 44.431, 44.408, 44.222, 44.013],
    }, // water
    Constituent {
        molar_mass_g_mol: 34.08088,
        hydrogen_atoms: 2.0,
        summation_factor: [0.1006, 0.0923, 0.092, 0.0898],
        gross_kj_mol: [562.93, 562.38, 562.36, 562.19, 562.01],
    }, // hydrogen sulfide
    Constituent {
        molar_mass_g_mol: 4.002602,
        hydrogen_atoms: 0.0,
        summation_factor: [-0.01, -0.01, -0.01, -0.01],
        gross_kj_mol: [0.0, 0.0, 0.0, 0.0, 0.0],
    }, // helium
    Constituent {
        molar_mass_g_mol: 39.948,
        hydrogen_atoms: 0.0,
        summation_factor: [0.0307, 0.0273, 0.0272, 0.0262],
        gross_kj_mol: [0.0, 0.0, 0.0, 0.0, 0.0],
    }, // argon
];
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn annex_d_example_three_including_neopentane() {
        // ISO example three contains neopentane as a separate species outside GERG-2008.
        let neopentane = Constituent {
            molar_mass_g_mol: 72.14878,
            hydrogen_atoms: 12.0,
            summation_factor: [0.2245, 0.204, 0.2033, 0.1979],
            gross_kj_mol: [3521.75, 3517.44, 3517.28, 3516.02, 3514.61],
        };
        let mix = [
            (0.922393, DATA[0]),
            (0.025358, DATA[3]),
            (0.015190, DATA[4]),
            (0.000523, DATA[6]),
            (0.001512, DATA[5]),
            (0.002846, DATA[8]),
            (0.002832, DATA[7]),
            (0.001015, neopentane),
            (0.002865, DATA[9]),
            (0.010230, DATA[1]),
            (0.015236, DATA[2]),
        ];
        let value = calculate_mixture(
            mix.into_iter(),
            CombustionTemperature::C0,
            MeteringTemperature::C0,
        );
        let v = value.volume.unwrap();
        for (actual, expected) in [
            (value.gross_j_mol, 938642.71916),
            (value.net_j_mol, 846171.030648),
            (v.gross_wobbe_j_m3, 53165738.51136471),
            (v.net_wobbe_j_m3, 47928042.0899478),
            (v.density_kg_m3, 0.8070076624641347),
            (v.relative_density, 0.6241135052585144),
        ] {
            assert!(
                (actual - expected).abs() <= 2e-12 * expected,
                "{actual} vs {expected}"
            );
        }
    }
}
