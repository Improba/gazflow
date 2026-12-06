//! Jeu de constituants du transport de qualité.
//!
//! Une [`Composition`] porte des fractions molaires par case. Le transport convertit ces
//! fractions en moles par kilogramme de mélange (`x_k / M`), grandeur conservée aux nœuds et
//! dans les lots. La masse molaire de la case `k` dépend du jeu : constituants GERG-2008, ou un
//! pseudo-constituant par source décrite par grandeurs globales. Le stationnaire et le
//! transitoire lisent les cases par cette seule abstraction.

use crate::gas::composition::{COMPONENT_COUNT, Composition};

/// Masses molaires par case de composition.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Constituents {
    /// Constituants GERG-2008 : les masses molaires sont celles de [`Composition`].
    #[default]
    Gerg,
    /// Une case par source de gaz, de masse molaire propre (kg/mol). Les cases inutilisées
    /// valent 1 : leur fraction est toujours nulle.
    Sources([f64; COMPONENT_COUNT]),
}

impl Constituents {
    /// Pseudo-constituants : `molar_masses_kg_mol[k]` est la masse molaire de la source `k`.
    pub fn sources(molar_masses_kg_mol: &[f64]) -> Self {
        let mut masses = [1.0; COMPONENT_COUNT];
        masses[..molar_masses_kg_mol.len()].copy_from_slice(molar_masses_kg_mol);
        Self::Sources(masses)
    }

    /// Masse molaire moyenne de la composition, en kg/mol.
    pub fn molar_mass_kg_mol(&self, composition: &Composition) -> f64 {
        match self {
            Self::Gerg => composition.molar_mass_kg_mol(),
            Self::Sources(masses) => composition
                .fractions()
                .iter()
                .zip(masses)
                .map(|(x, m)| x * m)
                .sum(),
        }
    }

    /// Moles de chaque case par kilogramme de mélange.
    pub fn concentrations_mol_kg(&self, composition: &Composition) -> [f64; COMPONENT_COUNT] {
        match self {
            Self::Gerg => composition.molar_concentrations_mol_kg(),
            Self::Sources(_) => {
                let molar_mass = self.molar_mass_kg_mol(composition);
                composition.fractions().map(|x| x / molar_mass)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::composition::Component;

    #[test]
    fn gerg_delegates_to_the_composition() {
        let c = Composition::methane_hydrogen(0.2).unwrap();
        assert_eq!(
            Constituents::Gerg.concentrations_mol_kg(&c),
            c.molar_concentrations_mol_kg()
        );
    }

    #[test]
    fn source_slots_use_their_own_molar_mass() {
        let set = Constituents::sources(&[0.016, 0.040]);
        let pure = Composition::pure(Component::ALL[1]);
        let c = set.concentrations_mol_kg(&pure);
        assert_eq!(c[1], 1.0 / 0.040);
        let half = Composition::from_components([
            (Component::ALL[0], 0.5),
            (Component::ALL[1], 0.5),
        ])
        .unwrap();
        assert!((set.molar_mass_kg_mol(&half) - 0.028).abs() < 1e-15);
    }
}
