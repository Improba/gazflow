//! Gaz décrit par des grandeurs globales, sans composition molaire.
//!
//! Chaque source est un pseudo-constituant du transport de qualité : la case `k` d'une
//! [`Composition`] porte la fraction molaire du gaz de la source `k`, de masse molaire propre.
//! Le mélange à un nœud est donc la même résolution molaire que pour des constituants réels.
//! Toute grandeur du mélange est la moyenne pondérée par les fractions molaires de celle des
//! sources, c'est-à-dire par les débits molaires entrants `ṅ = ṁ / M`.

use crate::{
    gas::{
        composition::{COMPONENT_COUNT, Component, Composition},
        eos::{Eos, EosError, EosSpecification, EosState, PseudoCritical, PseudoCriticalForm},
    },
    network::{GasSource, Network},
    units::{Pressure, Temperature},
};

use super::{Constituents, QualityInput};
use std::collections::BTreeMap;

/// Grandeurs globales publiées pour une source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlobalGas {
    pub molar_mass_kg_mol: f64,
    /// Masse volumique normale déclarée par la source, en kg/m³.
    pub normal_density_kg_m3: f64,
    /// Pouvoir calorifique volumique à la référence normale, en J/m³.
    pub calorific_value_j_m3: f64,
    pub pseudocritical_pressure_pa: f64,
    pub pseudocritical_temperature_k: f64,
    /// `cp_molaire(T) = A + B·T + C·T²` en J/(mol·K), T en kelvin.
    pub heat_capacity_coefficients: [f64; 3],
}

impl GlobalGas {
    /// Lit les grandeurs d'une source. Renvoie `None` si l'une des sept grandeurs manque.
    pub fn from_source(source: &GasSource) -> Option<Self> {
        Some(Self {
            molar_mass_kg_mol: source.molar_mass_kg_mol?,
            normal_density_kg_m3: source.normal_density_kg_m3?,
            calorific_value_j_m3: source.calorific_value_j_m3?,
            pseudocritical_pressure_pa: source.pseudocritical_pressure_pa_abs?.pascals(),
            pseudocritical_temperature_k: source.pseudocritical_temperature_k?.kelvin(),
            heat_capacity_coefficients: source.heat_capacity_coefficients?,
        })
    }

    /// Volume normal d'une mole, en m³/mol.
    pub fn molar_normal_volume_m3_mol(&self) -> f64 {
        self.molar_mass_kg_mol / self.normal_density_kg_m3
    }

    /// Pouvoir calorifique molaire, en J/mol.
    pub fn molar_calorific_value_j_mol(&self) -> f64 {
        self.calorific_value_j_m3 * self.molar_normal_volume_m3_mol()
    }

    fn validate(&self) -> Result<(), String> {
        let positive = [
            self.molar_mass_kg_mol,
            self.normal_density_kg_m3,
            self.calorific_value_j_m3,
            self.pseudocritical_pressure_pa,
            self.pseudocritical_temperature_k,
        ];
        let finite = self.heat_capacity_coefficients.iter().all(|c| c.is_finite());
        if positive.iter().all(|v| v.is_finite() && *v > 0.0) && finite {
            Ok(())
        } else {
            Err("global gas properties must be finite and positive".into())
        }
    }
}

/// Grandeurs d'un mélange de sources.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct GlobalMixture {
    pub molar_mass_kg_mol: f64,
    pub molar_normal_volume_m3_mol: f64,
    pub normal_density_kg_m3: f64,
    pub gross_j_mol: f64,
    pub gross_j_kg: f64,
    pub gross_j_m3: f64,
    pub pseudocritical_pressure_pa: f64,
    pub pseudocritical_temperature_k: f64,
    pub heat_capacity_coefficients: [f64; 3],
}

impl GlobalMixture {
    /// Chaleur massique molaire idéale à la température donnée, en J/(mol·K).
    pub fn molar_heat_capacity_j_mol_k(&self, temperature_k: f64) -> f64 {
        let [a, b, c] = self.heat_capacity_coefficients;
        a + temperature_k * (b + temperature_k * c)
    }
}

/// Sources décrites par grandeurs globales ; la position dans le jeu est la case de composition.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobalGasSet {
    ids: Vec<String>,
    gases: Vec<GlobalGas>,
}

impl GlobalGasSet {
    pub fn new(sources: Vec<(String, GlobalGas)>) -> Result<Self, String> {
        if sources.is_empty() || sources.len() > COMPONENT_COUNT {
            return Err(format!(
                "global gas sources must number between 1 and {COMPONENT_COUNT}, got {}",
                sources.len()
            ));
        }
        for (id, gas) in &sources {
            gas.validate().map_err(|why| format!("{id}: {why}"))?;
        }
        let (ids, gases) = sources.into_iter().unzip();
        Ok(Self { ids, gases })
    }

    /// Identifiants des sources, dans l'ordre des cases de composition.
    pub fn source_ids(&self) -> &[String] {
        &self.ids
    }

    /// Composition d'un gaz pur de la source `slot`.
    pub fn pure_composition(&self, slot: usize) -> Composition {
        Composition::pure(Component::ALL[slot])
    }

    /// Mélange à parts molaires égales, pour initialiser les nœuds sans apport.
    pub(crate) fn uniform_composition(&self) -> Composition {
        let mut fractions = [0.0; COMPONENT_COUNT];
        let share = 1.0 / self.gases.len() as f64;
        fractions[..self.gases.len()].fill(share);
        // La somme de n parts 1/n respecte la tolérance de somme ; sinon, repli sur la première source.
        Composition::new(fractions).unwrap_or_else(|_| self.pure_composition(0))
    }

    /// Masses molaires des pseudo-constituants : une case par source.
    pub fn constituents(&self) -> Constituents {
        Constituents::sources(
            &self.gases.iter().map(|g| g.molar_mass_kg_mol).collect::<Vec<_>>(),
        )
    }

    /// Mélange défini par les débits molaires `ṅ_k` de chaque source, en mol/s.
    pub fn mix_molar_flows(&self, molar_flows_mol_s: &[f64]) -> Result<GlobalMixture, String> {
        if molar_flows_mol_s.len() != self.gases.len()
            || molar_flows_mol_s.iter().any(|n| !(n.is_finite() && *n >= 0.0))
        {
            return Err("molar flows must be finite, nonnegative and one per source".into());
        }
        let total: f64 = molar_flows_mol_s.iter().sum();
        if total <= 0.0 {
            return Err("total molar flow must be positive".into());
        }
        let mut fractions = [0.0; COMPONENT_COUNT];
        for (x, n) in fractions.iter_mut().zip(molar_flows_mol_s) {
            *x = n / total;
        }
        Ok(self.mixture_of(&fractions))
    }

    /// Mélange correspondant à une composition sur les cases de sources.
    pub fn mixture(&self, composition: &Composition) -> GlobalMixture {
        self.mixture_of(composition.fractions())
    }

    fn mixture_of(&self, x: &[f64; COMPONENT_COUNT]) -> GlobalMixture {
        let (mut m, mut v, mut h, mut pc, mut tc) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut cp = [0.0; 3];
        for (gas, &x) in self.gases.iter().zip(x) {
            let volume = gas.molar_normal_volume_m3_mol();
            m += x * gas.molar_mass_kg_mol;
            v += x * volume;
            h += x * gas.calorific_value_j_m3 * volume;
            // Règle de Kay.
            pc += x * gas.pseudocritical_pressure_pa;
            tc += x * gas.pseudocritical_temperature_k;
            for (acc, c) in cp.iter_mut().zip(gas.heat_capacity_coefficients) {
                *acc += x * c;
            }
        }
        GlobalMixture {
            molar_mass_kg_mol: m,
            molar_normal_volume_m3_mol: v,
            normal_density_kg_m3: m / v,
            gross_j_mol: h,
            gross_j_kg: h / m,
            gross_j_m3: h / v,
            pseudocritical_pressure_pa: pc,
            pseudocritical_temperature_k: tc,
            heat_capacity_coefficients: cp,
        }
    }
}

/// Gaz décrit par grandeurs globales : jeu de sources et équation d'état pseudo-critique dont
/// les constantes sont celles du mélange local. La composition passée à `evaluate` porte les
/// fractions molaires des sources.
///
/// Le même objet sert au stationnaire et au transitoire. En transitoire, il se pose dans la
/// configuration par [`crate::steady::SteadyConfig::with_source_gas`], qui en fait aussi l'EOS.
#[derive(Clone, Debug)]
pub struct SourceGas {
    set: GlobalGasSet,
    form: PseudoCriticalForm,
    /// Identité de l'EOS pseudo-critique nominale fournie par l'étude, qui porte le modèle du sceau.
    specification: EosSpecification,
}

impl SourceGas {
    /// `nominal` ne sert qu'à choisir la forme pseudo-critique et à porter l'identité du modèle.
    pub fn new(set: GlobalGasSet, nominal: &dyn Eos) -> Result<Self, String> {
        let Some(specification) = nominal.specification() else {
            return Err("gas described by global properties requires an EOS specification".into());
        };
        let EosSpecification::PseudoCritical { form, .. } = specification else {
            return Err("gas described by global properties requires a pseudo-critical EOS".into());
        };
        Ok(Self {
            set,
            form,
            specification,
        })
    }

    /// Sources du réseau décrites par grandeurs globales, ou `None` si une source porte une
    /// composition molaire ou si aucune ne porte de grandeurs globales.
    pub fn for_network(
        network: &Network,
        input: &QualityInput,
        nominal: &dyn Eos,
    ) -> Result<Option<Self>, String> {
        let carried = network
            .gas_sources
            .values()
            .any(|properties| !properties.mole_fractions.is_empty());
        if carried || !input.injection_composition.is_empty() {
            return Ok(None);
        }
        input
            .global_sources(network, &BTreeMap::new())?
            .map(|set| Self::new(set, nominal))
            .transpose()
    }

    /// Sources, dans l'ordre des cases de composition.
    pub fn set(&self) -> &GlobalGasSet {
        &self.set
    }

    /// Grandeurs du mélange correspondant à une composition sur les cases de sources.
    pub fn mixture(&self, composition: &Composition) -> GlobalMixture {
        self.set.mixture(composition)
    }

    /// Masses molaires par case, pour le transport.
    pub fn constituents(&self) -> Constituents {
        self.set.constituents()
    }

    /// Recettes d'injection : le gaz pur de chaque source, puis celui qu'emprunte chaque nœud de
    /// `injection_gas`. Les nœuds absents prennent le mélange à parts égales (référence).
    pub fn recipes(
        &self,
        network: &Network,
        input: &QualityInput,
    ) -> Result<BTreeMap<String, Composition>, String> {
        let mut recipes: BTreeMap<String, Composition> = self
            .set
            .source_ids()
            .iter()
            .enumerate()
            .map(|(slot, id)| (id.clone(), self.set.pure_composition(slot)))
            .collect();
        for (node, source) in &input.injection_gas {
            let recipe = *recipes
                .get(source)
                .ok_or_else(|| format!("{node}: gas source {source} carries no usable gas"))?;
            recipes.entry(node.clone()).or_insert(recipe);
        }
        for node in &network.nodes {
            recipes
                .entry(node.id.clone())
                .or_insert_with(|| self.set.uniform_composition());
        }
        Ok(recipes)
    }
}

impl Eos for SourceGas {
    fn specification(&self) -> Option<EosSpecification> {
        Some(self.specification)
    }

    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<EosState, EosError> {
        let mixture = self.set.mixture(composition);
        let cp_j_kg_k = mixture.molar_heat_capacity_j_mol_k(temperature.kelvin())
            / mixture.molar_mass_kg_mol;
        PseudoCritical::new(
            Pressure::from_pascals(mixture.pseudocritical_pressure_pa)
                .map_err(|_| EosError::InvalidParameter("pseudocritical pressure"))?,
            Temperature::from_kelvin(mixture.pseudocritical_temperature_k)
                .map_err(|_| EosError::InvalidParameter("pseudocritical temperature"))?,
            mixture.molar_mass_kg_mol,
            cp_j_kg_k,
            self.form,
        )?
        .evaluate(pressure, temperature, composition)
    }
}
