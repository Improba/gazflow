//! Plug flow in pipe mass coordinates. Front and back follow the stored pipe orientation.

use crate::gas::composition::{COMPONENT_COUNT, Composition};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// One contiguous parcel. Mass is measured in kg, composition in mole fractions.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub mass_kg: f64,
    pub composition: Composition,
}

/// Ordered, nonempty material inventory in the stored orientation of a pipe.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "VecDeque<Batch>")]
pub struct BatchColumn(VecDeque<Batch>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Left,
    Right,
}

impl BatchColumn {
    /// Creates a single uniform parcel of the declared mass.
    pub fn uniform(mass_kg: f64, composition: Composition) -> Result<Self, String> {
        Self::from_batches([Batch {
            mass_kg,
            composition,
        }])
    }

    /// Builds a column from parcels in order from the `from` port to the `to` port.
    pub fn from_batches(parcels: impl IntoIterator<Item = Batch>) -> Result<Self, String> {
        VecDeque::from_iter(parcels).try_into()
    }

    /// Iterates over parcels in stored order.
    pub fn parcels(&self) -> impl DoubleEndedIterator<Item = &Batch> {
        self.0.iter()
    }

    /// Total linepack in kilograms.
    pub fn mass_kg(&self) -> f64 {
        self.parcels().map(|b| b.mass_kg).sum()
    }

    /// Total inventory of each constituent, in moles and GERG order.
    pub fn component_moles(&self) -> [f64; COMPONENT_COUNT] {
        let mut totals = [0.; COMPONENT_COUNT];
        for b in self.parcels() {
            for (sum, c) in totals
                .iter_mut()
                .zip(b.composition.molar_concentrations_mol_kg())
            {
                *sum += b.mass_kg * c;
            }
        }
        totals
    }

    /// The mixture occupying a physical cell spanning this interval of cumulative stored mass.
    pub fn mean_between(&self, left_kg: f64, right_kg: f64) -> Result<Composition, String> {
        if !(left_kg.is_finite() && right_kg.is_finite() && 0. <= left_kg && left_kg < right_kg) {
            return Err("invalid mass interval".into());
        }
        let mut coordinate = 0.;
        let mut moles = [0.; COMPONENT_COUNT];
        let mut first = None;
        let mut homogeneous = true;
        for batch in self.parcels() {
            let next = coordinate + batch.mass_kg;
            let overlap = next.min(right_kg) - coordinate.max(left_kg);
            if overlap > 0. {
                homogeneous &= *first.get_or_insert(batch.composition) == batch.composition;
                for (sum, c) in moles
                    .iter_mut()
                    .zip(batch.composition.molar_concentrations_mol_kg())
                {
                    *sum += overlap * c;
                }
            }
            coordinate = next;
            if coordinate >= right_kg {
                break;
            }
        }
        if right_kg - coordinate > 16. * f64::EPSILON * right_kg {
            return Err("cell mass interval exceeds stored pipe inventory".into());
        }
        if homogeneous {
            return first.ok_or_else(|| "empty material interval".into());
        }
        Composition::from_molar_concentrations(moles.map(|v| v / (right_kg - left_kg)))
            .map_err(|why| why.to_string())
    }

    pub(super) fn at(&self, end: End) -> Option<&Batch> {
        match end {
            End::Left => self.0.front(),
            End::Right => self.0.back(),
        }
    }

    fn at_mut(&mut self, end: End) -> Option<&mut Batch> {
        match end {
            End::Left => self.0.front_mut(),
            End::Right => self.0.back_mut(),
        }
    }

    /// A step up to this time only exposes the currently visible packages at each port.
    pub(super) fn next_front_s(&self, outward_kg_s: [f64; 2]) -> f64 {
        if self.0.len() == 1 {
            let outgoing = outward_kg_s.iter().sum::<f64>();
            if outgoing > 0. {
                return self.0[0].mass_kg / outgoing;
            }
        }
        [End::Left, End::Right]
            .into_iter()
            .zip(outward_kg_s)
            .filter(|(_, q)| *q > 0.)
            .filter_map(|(end, q)| self.at(end).map(|p| p.mass_kg / q))
            .fold(f64::INFINITY, f64::min)
    }

    pub(super) fn withdraw_ports(&mut self, mass_kg: [f64; 2]) -> Result<(), String> {
        if self.0.len() == 1 {
            self.withdraw(End::Left, mass_kg.into_iter().sum())
        } else {
            self.withdraw(End::Left, mass_kg[0])?;
            self.withdraw(End::Right, mass_kg[1])
        }
    }

    fn withdraw(&mut self, end: End, mass_kg: f64) -> Result<(), String> {
        if mass_kg == 0. {
            return Ok(());
        }
        let b = self.at_mut(end).ok_or("no remaining material at outflow")?;
        let difference = b.mass_kg - mass_kg;
        let roundoff_kg = 8. * f64::EPSILON * b.mass_kg;
        if !mass_kg.is_finite() || difference < -roundoff_kg {
            return Err("step crosses an unprocessed composition front".into());
        }
        if difference <= roundoff_kg {
            // At a front the division for event time and the following product
            // can differ by roundoff. This discrepancy enters the stock balance.
            match end {
                End::Left => self.0.pop_front(),
                End::Right => self.0.pop_back(),
            };
        } else {
            b.mass_kg = difference;
        }
        Ok(())
    }

    pub(super) fn feed(
        &mut self,
        end: End,
        incoming: Batch,
        merge_tolerance: f64,
    ) -> Result<(), String> {
        if incoming.mass_kg == 0. {
            return Ok(());
        }
        if !incoming.mass_kg.is_finite() || incoming.mass_kg < 0. {
            return Err("incoming parcel mass must be finite and positive".into());
        }
        if let Some(b) = self.at_mut(end) {
            let distance = b
                .composition
                .fractions()
                .iter()
                .zip(incoming.composition.fractions())
                .map(|(x, y)| (x - y).abs())
                .fold(0., f64::max);
            if distance <= merge_tolerance {
                let mass = b.mass_kg + incoming.mass_kg;
                if !mass.is_finite() {
                    return Err("nonfinite merged parcel mass".into());
                }
                if b.composition != incoming.composition {
                    let old = b.composition.molar_concentrations_mol_kg();
                    let new = incoming.composition.molar_concentrations_mol_kg();
                    let w = incoming.mass_kg / mass;
                    b.composition =
                        Composition::from_molar_concentrations(std::array::from_fn(|i| {
                            old[i] * (1. - w) + new[i] * w
                        }))
                        .map_err(|why| why.to_string())?;
                }
                b.mass_kg = mass;
                return Ok(());
            }
        }
        match end {
            End::Left => self.0.push_front(incoming),
            End::Right => self.0.push_back(incoming),
        }
        Ok(())
    }
}

impl TryFrom<VecDeque<Batch>> for BatchColumn {
    type Error = String;

    fn try_from(parcels: VecDeque<Batch>) -> Result<Self, Self::Error> {
        if parcels.is_empty()
            || parcels
                .iter()
                .any(|b| !b.mass_kg.is_finite() || b.mass_kg <= 0.0)
            || !parcels.iter().map(|b| b.mass_kg).sum::<f64>().is_finite()
        {
            return Err("pipe inventory requires finite positive parcel masses".into());
        }
        Ok(Self(parcels))
    }
}
