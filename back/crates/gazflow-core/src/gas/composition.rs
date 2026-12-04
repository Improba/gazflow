//! Mole fractions and molar masses in the component order of NIST GERG-2008.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Number of components in GERG-2008.
pub const COMPONENT_COUNT: usize = 21;
/// Acceptance tolerance on the sum of mole fractions, for floating-point round-off.
pub const MOLE_FRACTION_SUM_TOLERANCE: f64 = 1e-12;

/// GERG-2008 component and zero-based index in the NIST component order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Component {
    Methane,
    Nitrogen,
    CarbonDioxide,
    Ethane,
    Propane,
    Isobutane,
    NButane,
    Isopentane,
    NPentane,
    NHexane,
    NHeptane,
    NOctane,
    NNonane,
    NDecane,
    Hydrogen,
    Oxygen,
    CarbonMonoxide,
    Water,
    HydrogenSulfide,
    Helium,
    Argon,
}

impl Component {
    /// All components in array order.
    pub const ALL: [Self; COMPONENT_COUNT] = [
        Self::Methane,
        Self::Nitrogen,
        Self::CarbonDioxide,
        Self::Ethane,
        Self::Propane,
        Self::Isobutane,
        Self::NButane,
        Self::Isopentane,
        Self::NPentane,
        Self::NHexane,
        Self::NHeptane,
        Self::NOctane,
        Self::NNonane,
        Self::NDecane,
        Self::Hydrogen,
        Self::Oxygen,
        Self::CarbonMonoxide,
        Self::Water,
        Self::HydrogenSulfide,
        Self::Helium,
        Self::Argon,
    ];

    /// Molar mass on the GERG reference basis, in kg/mol.
    pub fn molar_mass_kg_mol(self) -> f64 {
        // NIST AGA8 C/GERG2008.cpp, SetupGERG(), MMiGERG in g/mol.
        // https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp#L676-L696
        const MOLAR_MASS_G_MOL: [f64; COMPONENT_COUNT] = [
            16.04246, 28.0134, 44.0095, 30.06904, 44.09562, 58.1222, 58.1222, 72.14878, 72.14878,
            86.17536, 100.20194, 114.22852, 128.2551, 142.28168, 2.01588, 31.9988, 28.0101,
            18.01528, 34.08088, 4.002602, 39.948,
        ];
        MOLAR_MASS_G_MOL[self as usize] / 1000.0
    }
}

/// Invalid mixture input.
#[derive(Clone, Copy, Debug, Error, PartialEq)]
pub enum CompositionError {
    #[error("invalid mole fraction for {component:?}: {value}")]
    InvalidFraction { component: Component, value: f64 },
    #[error("mole fractions sum to {0}, expected 1 within {MOLE_FRACTION_SUM_TOLERANCE}")]
    InvalidSum(f64),
    #[error("mole fraction supplied twice for {0:?}")]
    DuplicateComponent(Component),
    #[error("total molar concentration must be finite and positive, got {0}")]
    InvalidConcentrationTotal(f64),
}

/// Checked mole fractions. Construction keeps the ratios that the caller supplied.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f64; COMPONENT_COUNT]", into = "[f64; COMPONENT_COUNT]")]
pub struct Composition([f64; COMPONENT_COUNT]);

impl Composition {
    /// Checks the range of each mole fraction and their sum. Fractions are never rescaled.
    pub fn new(fractions: [f64; COMPONENT_COUNT]) -> Result<Self, CompositionError> {
        for (component, value) in Component::ALL.into_iter().zip(fractions) {
            if !(0.0..=1.0).contains(&value) {
                return Err(CompositionError::InvalidFraction { component, value });
            }
        }
        let sum: f64 = fractions.into_iter().sum();
        if (sum - 1.0).abs() > MOLE_FRACTION_SUM_TOLERANCE {
            return Err(CompositionError::InvalidSum(sum));
        }
        Ok(Self(fractions))
    }

    /// Constructs a sparse mixture from typed component-fraction pairs.
    pub fn from_components(
        components: impl IntoIterator<Item = (Component, f64)>,
    ) -> Result<Self, CompositionError> {
        let mut fractions = [0.0; COMPONENT_COUNT];
        let mut present = [false; COMPONENT_COUNT];
        for (component, fraction) in components {
            let index = component as usize;
            if present[index] {
                return Err(CompositionError::DuplicateComponent(component));
            }
            present[index] = true;
            fractions[index] = fraction;
        }
        Self::new(fractions)
    }

    /// Pure fluid.
    pub const fn pure(component: Component) -> Self {
        let mut fractions = [0.0; COMPONENT_COUNT];
        fractions[component as usize] = 1.0;
        Self(fractions)
    }

    /// Dry hydrogen and methane at the given hydrogen mole fraction.
    pub fn methane_hydrogen(hydrogen: f64) -> Result<Self, CompositionError> {
        Self::from_components([
            (Component::Hydrogen, hydrogen),
            (Component::Methane, 1.0 - hydrogen),
        ])
    }

    /// Moles of each constituent per kilogram of the mixture, in GERG order.
    pub fn molar_concentrations_mol_kg(&self) -> [f64; COMPONENT_COUNT] {
        let molar_mass = self.molar_mass_kg_mol();
        self.0.map(|fraction| fraction / molar_mass)
    }

    /// Converts transported molar concentrations in mol/kg to mole fractions.
    /// This preserves constituent ratios and rejects an empty or invalid mixture.
    pub fn from_molar_concentrations(
        concentrations: [f64; COMPONENT_COUNT],
    ) -> Result<Self, CompositionError> {
        let total: f64 = concentrations.iter().sum();
        if !(total.is_finite() && total > 0.0) {
            return Err(CompositionError::InvalidConcentrationTotal(total));
        }
        Self::new(concentrations.map(|concentration| concentration / total))
    }

    /// Mole fractions in GERG ordering.
    pub const fn fractions(&self) -> &[f64; COMPONENT_COUNT] {
        &self.0
    }

    /// Mole fraction of one component.
    pub const fn fraction(&self, component: Component) -> f64 {
        self.0[component as usize]
    }

    /// Mole-weighted molar mass in kg/mol, on the GERG reference basis.
    pub fn molar_mass_kg_mol(&self) -> f64 {
        Component::ALL
            .into_iter()
            .zip(self.0)
            .map(|(component, x)| component.molar_mass_kg_mol() * x)
            .sum()
    }
}

impl TryFrom<[f64; COMPONENT_COUNT]> for Composition {
    type Error = CompositionError;
    fn try_from(fractions: [f64; COMPONENT_COUNT]) -> Result<Self, Self::Error> {
        Self::new(fractions)
    }
}

impl From<Composition> for [f64; COMPONENT_COUNT] {
    fn from(composition: Composition) -> Self {
        composition.0
    }
}

/// Named, documented dry gas recipes. The H and B recipes are examples of their gas family.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    MethanePur,
    G25,
    GazH,
    GazB,
    #[serde(rename = "h2_10")]
    H10,
    #[serde(rename = "h2_20")]
    H20,
    #[serde(rename = "h2_50")]
    H50,
    #[serde(rename = "h2_100")]
    H100,
}

impl Preset {
    /// Mole fractions from the pinned recipe.
    pub fn composition(self) -> Composition {
        use Component::*;
        match self {
            Self::MethanePur => Composition::pure(Methane), // EN 437:2021, table 2, reference gas G20.
            Self::G25 => Composition::from_components([(Methane, 0.86), (Nitrogen, 0.14)]).unwrap(), // EN 437:2021, table 2.
            // GERG TM15, table 8.1. NIST1 row: publication rounds the totals to 100.001 mol %.
            // The recipe explicitly converts the reported parts to fractions using their actual sum.
            Self::GazH => Composition::from_components([
                (Methane, 96522.0 / 100001.0),
                (Nitrogen, 260.0 / 100001.0),
                (CarbonDioxide, 596.0 / 100001.0),
                (Ethane, 1819.0 / 100001.0),
                (Propane, 460.0 / 100001.0),
                (NButane, 101.0 / 100001.0),
                (Isobutane, 98.0 / 100001.0),
                (NPentane, 32.0 / 100001.0),
                (Isopentane, 47.0 / 100001.0),
                (NHexane, 66.0 / 100001.0),
            ])
            .unwrap(),
            // GERG TM15, table 8.1, the nitrogen-rich GU1 reference gas.
            Self::GazB => Composition::from_components([
                (Methane, 0.81441),
                (Nitrogen, 0.13465),
                (CarbonDioxide, 0.00985),
                (Ethane, 0.033),
                (Propane, 0.00605),
                (NButane, 0.00104),
                (Isobutane, 0.001),
            ])
            .unwrap(),
            Self::H10 => Composition::methane_hydrogen(0.10).unwrap(),
            Self::H20 => Composition::methane_hydrogen(0.20).unwrap(),
            Self::H50 => Composition::methane_hydrogen(0.50).unwrap(),
            Self::H100 => Composition::pure(Hydrogen),
        }
    }
}
