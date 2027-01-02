//! Plug flow in pipe mass coordinates. Front and back follow the stored pipe orientation.

use crate::{
    elements::pipe::STANDARD_GRAVITY_M_S2,
    gas::{
        composition::{COMPONENT_COUNT, Composition, CompositionError},
        eos::Eos,
    },
    quality::{Constituents, transport::ParcelReduction},
    thermal::enthalpy::temperature_at_enthalpy,
    units::{Pressure, Temperature},
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// One contiguous parcel. Mass is measured in kg, composition in mole fractions.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub mass_kg: f64,
    pub composition: Composition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) thermal: Option<BatchThermal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) origins: Option<Box<[f64]>>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BatchThermal {
    pub enthalpy_with_elevation_j_kg: f64,
    pub temperature_k: Temperature,
}

impl Batch {
    /// Creates a material parcel for isothermal transport.
    pub fn isothermal(mass_kg: f64, composition: Composition) -> Self {
        Self {
            mass_kg,
            composition,
            thermal: None,
            origins: None,
        }
    }

    /// Creates a thermal parcel with EOS enthalpy at the parcel's reference
    /// position and temperature. Gravity uses the elevation datum of the network.
    pub fn thermal(
        mass_kg: f64,
        composition: Composition,
        eos: &dyn Eos,
        pressure: Pressure,
        temperature: Temperature,
        elevation_m: f64,
    ) -> Result<Self, String> {
        let h = eos
            .evaluate(pressure, temperature, &composition)
            .map_err(|why| why.to_string())?
            .values
            .enthalpy_j_kg;
        let enthalpy_with_elevation_j_kg = h + STANDARD_GRAVITY_M_S2 * elevation_m;
        if !(mass_kg.is_finite() && mass_kg > 0. && enthalpy_with_elevation_j_kg.is_finite()) {
            return Err("invalid thermal parcel mass or enthalpy".into());
        }
        Ok(Self {
            mass_kg,
            composition,
            origins: None,
            thermal: Some(BatchThermal {
                enthalpy_with_elevation_j_kg,
                temperature_k: temperature,
            }),
        })
    }

    /// Representative parcel temperature, if thermal transport is enabled.
    pub fn temperature(&self) -> Option<Temperature> {
        self.thermal.map(|state| state.temperature_k)
    }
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
        Self::from_batches([Batch::isothermal(mass_kg, composition)])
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
        self.component_moles_in(&Constituents::Gerg)
    }

    /// Total inventory of each case of the constituent set, in moles.
    pub fn component_moles_in(&self, constituents: &Constituents) -> [f64; COMPONENT_COUNT] {
        let mut totals = [0.; COMPONENT_COUNT];
        for b in self.parcels() {
            for (sum, c) in totals
                .iter_mut()
                .zip(constituents.concentrations_mol_kg(&b.composition))
            {
                *sum += b.mass_kg * c;
            }
        }
        totals
    }

    /// The mixture occupying a physical cell spanning this interval of cumulative stored mass.
    pub fn mean_between(&self, left_kg: f64, right_kg: f64) -> Result<Composition, String> {
        self.mean_between_in(&Constituents::Gerg, left_kg, right_kg)
    }

    /// As `mean_between`, for any constituent set.
    pub fn mean_between_in(
        &self,
        constituents: &Constituents,
        left_kg: f64,
        right_kg: f64,
    ) -> Result<Composition, String> {
        self.scan().mean_between_in(constituents, left_kg, right_kg)
    }

    /// Mass-average enthalpy and composition on a cell, flashed at its centre
    /// pressure and elevation to recover its representative temperature.
    pub fn thermal_mean_between(
        &self,
        left_kg: f64,
        right_kg: f64,
        eos: &dyn Eos,
        pressure: Pressure,
        elevation_m: f64,
    ) -> Result<(Composition, Temperature), String> {
        self.scan()
            .thermal_mean_between(left_kg, right_kg, eos, pressure, elevation_m)
    }

    /// Read successive cells in stored order, for one immutable parcel inventory.
    pub(crate) fn scan(&self) -> CellScan<'_> {
        CellScan {
            column: self,
            index: 0,
            coordinate_kg: 0.0,
        }
    }
}

/// Cursor at the left edge of the first parcel still needed by the next cell.
#[derive(Clone)]
pub(crate) struct CellScan<'a> {
    column: &'a BatchColumn,
    index: usize,
    coordinate_kg: f64,
}

impl CellScan<'_> {
    fn mean_between_in(
        &mut self,
        constituents: &Constituents,
        left_kg: f64,
        right_kg: f64,
    ) -> Result<Composition, String> {
        let mut moles = [0.; COMPONENT_COUNT];
        let mut first = None;
        let mut homogeneous = true;
        self.visit_interval(left_kg, right_kg, |batch, overlap| {
            homogeneous &= *first.get_or_insert(batch.composition) == batch.composition;
            for (sum, c) in moles
                .iter_mut()
                .zip(constituents.concentrations_mol_kg(&batch.composition))
            {
                *sum += overlap * c;
            }
            Ok(())
        })?;
        if homogeneous {
            return first.ok_or_else(|| "empty material interval".into());
        }
        Composition::from_molar_concentrations(moles.map(|v| v / (right_kg - left_kg)))
            .map_err(|why| why.to_string())
    }

    /// Revisit only the overlapping parcels for the enthalpy integral.
    pub(crate) fn thermal_mean_between(
        &mut self,
        left_kg: f64,
        right_kg: f64,
        eos: &dyn Eos,
        pressure: Pressure,
        elevation_m: f64,
    ) -> Result<(Composition, Temperature), String> {
        let mix = self
            .clone()
            .mean_between_in(&Constituents::Gerg, left_kg, right_kg)?;
        let mut enthalpy = 0.0;
        let mut temperatures = 0.0;
        let mut mass = 0.0;
        self.visit_interval(left_kg, right_kg, |batch, overlap| {
            let thermal = batch
                .thermal
                .ok_or("material interval has an isothermal parcel")?;
            enthalpy += overlap * thermal.enthalpy_with_elevation_j_kg;
            temperatures += overlap * thermal.temperature_k.kelvin();
            mass += overlap;
            Ok(())
        })?;
        let initial =
            Temperature::from_kelvin(temperatures / mass).map_err(|why| why.to_string())?;
        let value = temperature_at_enthalpy(
            eos,
            &mix,
            pressure,
            enthalpy / mass - STANDARD_GRAVITY_M_S2 * elevation_m,
            initial,
        )?;
        Ok((mix, value))
    }

    pub(crate) fn visit_interval(
        &mut self,
        left_kg: f64,
        right_kg: f64,
        mut visit: impl FnMut(&Batch, f64) -> Result<(), String>,
    ) -> Result<(), String> {
        if !(left_kg.is_finite() && right_kg.is_finite() && 0. <= left_kg && left_kg < right_kg) {
            return Err("invalid mass interval".into());
        }
        if left_kg < self.coordinate_kg {
            return Err("material scan cannot move backwards".into());
        }
        let mut coordinate = self.coordinate_kg;
        let mut visited = false;
        for batch in self.column.0.range(self.index..) {
            let next = coordinate + batch.mass_kg;
            let overlap = next.min(right_kg) - coordinate.max(left_kg);
            if overlap > 0. {
                visit(batch, overlap)?;
                visited = true;
            }
            // Keep a straddling parcel and its original left edge. Never
            // subtract a consumed mass from it or change the sum order.
            if next <= right_kg {
                self.index += 1;
                self.coordinate_kg = next;
            }
            coordinate = next;
            if coordinate >= right_kg {
                break;
            }
        }
        if !visited || right_kg - coordinate > 16. * f64::EPSILON * right_kg {
            return Err("cell mass interval exceeds stored pipe inventory".into());
        }
        Ok(())
    }
}

impl BatchColumn {
    pub(super) fn parcels_mut(&mut self) -> impl Iterator<Item = &mut Batch> {
        self.0.iter_mut()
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

    /// True if a whole parcel was removed. Only then can either outlet
    /// expose another composition, even if the column is refilled immediately.
    #[inline]
    pub(super) fn withdraw_ports(&mut self, mass_kg: [f64; 2]) -> Result<bool, String> {
        let count = self.0.len();
        if count == 1 {
            self.withdraw(End::Left, mass_kg.into_iter().sum())?;
        } else {
            self.withdraw(End::Left, mass_kg[0])?;
            self.withdraw(End::Right, mass_kg[1])?;
        }
        Ok(self.0.len() != count)
    }

    /// Adds gas like the last parcel at an end, or takes parcels back when the mass is negative.
    /// For small corrections of a predicted inventory only: a balance never uses it.
    pub(super) fn shift(&mut self, end: End, mass_kg: f64) -> Result<(), String> {
        let mut excess = -mass_kg;
        while let Some(mass) = self.at(end).map(|parcel| parcel.mass_kg)
            && excess >= mass
        {
            self.withdraw(end, mass)?;
            excess -= mass;
        }
        match self.at_mut(end) {
            Some(parcel) if excess.is_finite() => {
                parcel.mass_kg -= excess;
                Ok(())
            }
            _ => Err("a correction would empty the pipe".into()),
        }
    }

    #[inline]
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

    /// The indexed sweep has already validated that the whole inventory is
    /// isothermal and unaudited. Avoid constructing a temporary Batch for
    /// the common case of repeated injections with identical fractions.
    #[inline]
    pub(super) fn feed_isothermal(
        &mut self,
        end: End,
        mass_kg: f64,
        recipe: &Composition,
        merge_tolerance: f64,
        reduction: Option<&ParcelReduction>,
        constituents: &Constituents,
    ) -> Result<bool, String> {
        if mass_kg > 0.0
            && mass_kg.is_finite()
            && let Some(inlet) = self.at_mut(end)
            && inlet.composition == *recipe
        {
            debug_assert!(inlet.thermal.is_none() && inlet.origins.is_none());
            let mass = inlet.mass_kg + mass_kg;
            if !mass.is_finite() {
                return Err("nonfinite merged parcel mass".into());
            }
            inlet.mass_kg = mass;
            return Ok(false);
        }
        self.feed(
            end,
            Batch::isothermal(mass_kg, *recipe),
            merge_tolerance,
            reduction,
            None,
            constituents,
        )
    }

    /// True if the opposite port gained material after emptying or its
    /// visible composition changed. The feeding port itself cannot be an
    /// outlet under the same signed flux. This flag only tracks composition.
    pub(super) fn feed(
        &mut self,
        end: End,
        incoming: Batch,
        merge_tolerance: f64,
        reduction: Option<&ParcelReduction>,
        thermal_merge: Option<&ThermalMerge<'_>>,
        constituents: &Constituents,
    ) -> Result<bool, String> {
        if incoming.mass_kg == 0. {
            return Ok(false);
        }
        if !incoming.mass_kg.is_finite() || incoming.mass_kg < 0. {
            return Err("incoming parcel mass must be finite and positive".into());
        }
        let single = self.0.len() == 1;
        if let Some(b) = self.at_mut(end) {
            // Equal fractions pass every class boundary and protected threshold.
            // Keep the stored composition, including the sign of any zero.
            let identical = b.composition == incoming.composition;
            let compatible = if identical {
                true
            } else if let Some(policy) = reduction {
                policy.same_class(&b.composition, &incoming.composition)
            } else {
                b.composition
                    .fractions()
                    .iter()
                    .zip(incoming.composition.fractions())
                    .all(|(x, y)| (x - y).abs() <= merge_tolerance)
            };
            let origins_compatible = match (&b.origins, &incoming.origins) {
                (Some(a), Some(b)) => {
                    a.len() == b.len()
                        && a.iter().zip(b.iter()).all(|(a, b)| (a - b).abs() <= 1e-12)
                }
                (None, None) => true,
                _ => false,
            };
            if compatible && origins_compatible {
                let mass = b.mass_kg + incoming.mass_kg;
                if !mass.is_finite() {
                    return Err("nonfinite merged parcel mass".into());
                }
                if identical
                    && b.origins.is_none()
                    && b.thermal.is_none()
                    && incoming.thermal.is_none()
                {
                    b.mass_kg = mass;
                    return Ok(false);
                }
                let w = incoming.mass_kg / mass;
                let composition = if identical {
                    b.composition
                } else if reduction.is_some() && b.thermal.is_none() && incoming.thermal.is_none() {
                    // Convert the mass weights to mole weights before
                    // interpolating. Start at the larger contribution so
                    // that the smaller weight is never computed as 1 - x.
                    let a =
                        (b.mass_kg / mass) * constituents.molar_mass_kg_mol(&incoming.composition);
                    let c = w * constituents.molar_mass_kg_mol(&b.composition);
                    let (base, other, weight) = if a >= c {
                        (
                            b.composition.fractions(),
                            incoming.composition.fractions(),
                            c / (a + c),
                        )
                    } else {
                        (
                            incoming.composition.fractions(),
                            b.composition.fractions(),
                            a / (a + c),
                        )
                    };
                    Composition::new(std::array::from_fn(|i| {
                        base[i] + weight * (other[i] - base[i])
                    }))
                    .or_else(|why| {
                        if !matches!(why, CompositionError::InvalidSum(_)) {
                            return Err(why);
                        }
                        // Rounding repeated interpolations can exhaust the sum
                        // tolerance. Rebuild the mixture from both inventories,
                        // keeping even the smaller mass share independently.
                        let old = constituents.concentrations_mol_kg(&b.composition);
                        let new = constituents.concentrations_mol_kg(&incoming.composition);
                        let retained = b.mass_kg / mass;
                        Composition::from_molar_concentrations(std::array::from_fn(|i| {
                            retained * old[i] + w * new[i]
                        }))
                    })
                    .map_err(|why| why.to_string())?
                } else {
                    let old = constituents.concentrations_mol_kg(&b.composition);
                    let new = constituents.concentrations_mol_kg(&incoming.composition);
                    Composition::from_molar_concentrations(std::array::from_fn(|i| {
                        old[i] * (1. - w) + new[i] * w
                    }))
                    .map_err(|why| why.to_string())?
                };
                // Recheck because rounding can place the mean on an adjacent class boundary.
                if identical
                    || reduction
                        .is_none_or(|policy| policy.same_class(&b.composition, &composition))
                {
                    let thermal = match (b.thermal, incoming.thermal) {
                        (None, None) => Some(None),
                        (Some(a), Some(c)) => thermal_merge
                            .and_then(|rule| rule.merge(a, c, w, &composition))
                            .map(Some),
                        _ => None,
                    };
                    if let Some(thermal) = thermal {
                        // Rounding can leave a mixture unchanged. Preserve
                        // the distinction between +0 and -0 for cached nodes.
                        let changed = single
                            && !identical
                            && b.composition.fractions().map(f64::to_bits)
                                != composition.fractions().map(f64::to_bits);
                        b.composition = composition;
                        b.mass_kg = mass;
                        b.thermal = thermal;
                        if let Some((origin, feed)) =
                            b.origins.as_mut().zip(incoming.origins.as_ref())
                        {
                            for (old, new) in origin.iter_mut().zip(feed.iter()) {
                                *old += w * (new - *old);
                            }
                        }
                        return Ok(changed);
                    }
                }
            }
        }
        if let Some(policy) = reduction
            && self.0.len() >= policy.max_parcels_per_pipe
        {
            return Err(format!(
                "limit of {} parcels reached without an admissible inlet merge",
                policy.max_parcels_per_pipe
            ));
        }
        match end {
            End::Left => self.0.push_front(incoming),
            End::Right => self.0.push_back(incoming),
        }
        Ok(self.0.len() == 1)
    }
}

/// Rule for merging two thermal parcels at an inlet. Two parcels merge when
/// their temperatures differ by at most `tolerance_k`. The merged parcel keeps
/// the total mass, the moles of each constituent and the total `m (h + gz)`
/// exactly; its temperature is the EOS inversion of the merged enthalpy at
/// the pressure and elevation of the feeding node, never an average of `T`.
pub(super) struct ThermalMerge<'a> {
    pub eos: &'a dyn Eos,
    pub pressure: Pressure,
    pub potential_j_kg: f64,
    pub tolerance_k: f64,
}

impl ThermalMerge<'_> {
    fn merge(
        &self,
        old: BatchThermal,
        new: BatchThermal,
        weight: f64,
        composition: &Composition,
    ) -> Option<BatchThermal> {
        let (ta, tb) = (old.temperature_k.kelvin(), new.temperature_k.kelvin());
        if (ta - tb).abs() > self.tolerance_k {
            return None;
        }
        let a = old.enthalpy_with_elevation_j_kg;
        let h = a + weight * (new.enthalpy_with_elevation_j_kg - a);
        let guess = Temperature::from_kelvin(ta + weight * (tb - ta)).ok()?;
        let temperature = temperature_at_enthalpy(
            self.eos,
            composition,
            self.pressure,
            h - self.potential_j_kg,
            guess,
        )
        .ok()?;
        Some(BatchThermal {
            enthalpy_with_elevation_j_kg: h,
            temperature_k: temperature,
        })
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
            || parcels.iter().any(|b| {
                b.thermal
                    .is_some_and(|s| !s.enthalpy_with_elevation_j_kg.is_finite())
            })
        {
            return Err("pipe inventory requires finite positive parcel masses".into());
        }
        Ok(Self(parcels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::composition::Component;

    fn column() -> BatchColumn {
        let [methane, hydrogen] = [Component::Methane, Component::Hydrogen].map(Composition::pure);
        BatchColumn::from_batches([
            Batch::isothermal(2.0, methane),
            Batch::isothermal(3.0, hydrogen),
        ])
        .unwrap()
    }

    fn masses(column: &BatchColumn) -> Vec<f64> {
        column.parcels().map(|parcel| parcel.mass_kg).collect()
    }

    #[test]
    fn thermal_scan_matches_fresh_integrals_at_and_across_parcel_edges() {
        let eos = crate::gas::eos::IdealGas::new(2200.0).unwrap();
        let p = Pressure::from_pascals(3e6).unwrap();
        let batches = [0.1, 0.2, 0.3, 0.4, 2.1].map(|m| {
            let mixture = Composition::methane_hydrogen(m / 5.0).unwrap();
            let temp = Temperature::from_kelvin(280.0 + 10.0 * m).unwrap();
            Batch::thermal(m, mixture, &eos, p, temp, 5.0 * m).unwrap()
        });
        let mut column = BatchColumn::from_batches(batches).unwrap();
        for _ in 0..2 {
            let mut scan = column.scan();
            let mut left = 0.0;
            // 0.3 and 0.1 + 0.2 differ by one ulp. A cell can also span
            // several parcels, or divide one parcel into multiple cells.
            for right in [0.1, 0.3, 0.35, 0.41, 2.0, column.mass_kg()] {
                let fresh = column
                    .thermal_mean_between(left, right, &eos, p, 12.0)
                    .unwrap();
                let next = scan
                    .thermal_mean_between(left, right, &eos, p, 12.0)
                    .unwrap();
                assert_eq!(next, fresh);
                left = right;
            }
            assert_eq!(scan.index, column.0.len());
            assert_eq!(scan.coordinate_kg, column.mass_kg());
            assert!(scan.thermal_mean_between(0.0, left, &eos, p, 12.0).is_err());
            assert!(
                scan.thermal_mean_between(left, left + 1.0, &eos, p, 12.0)
                    .is_err()
            );
            column.0.make_contiguous().reverse();
        }
    }

    #[test]
    fn withdrawals_signal_whole_parcels_including_a_shared_last_parcel() {
        let mut gas = column();
        assert!(!gas.withdraw_ports([1., 1.]).unwrap());
        assert!(gas.withdraw_ports([0., 2.]).unwrap());
        assert_eq!(masses(&gas), [1.]);
        assert!(gas.withdraw_ports([0.25, 0.75]).unwrap());
        assert!(gas.at(End::Left).is_none());
    }

    #[test]
    fn inlet_changes_reach_the_opposite_port_only_in_a_single_parcel() {
        let policy = ParcelReduction {
            max_parcels_per_pipe: 2,
            mole_fraction_bin_width: 0.01,
            protected_mole_fractions: Default::default(),
        };
        let sources = Constituents::sources(&[0.016, 0.020]);
        let mix = |x| {
            Composition::from_components([(Component::Methane, x), (Component::Nitrogen, 1. - x)])
                .unwrap()
        };
        for end in [End::Left, End::Right] {
            let mut gas = BatchColumn::uniform(1., mix(0.531)).unwrap();
            let mut feed = |x| {
                gas.feed(
                    end,
                    Batch::isothermal(1., mix(x)),
                    0.,
                    Some(&policy),
                    None,
                    &sources,
                )
                .unwrap()
            };
            assert!(!feed(0.531));
            assert!(feed(0.532));
            assert!(!feed(0.631));
            assert!(!feed(0.632));
            assert_eq!(gas.at(end).unwrap().mass_kg, 2.);
            assert_eq!(gas.mass_kg(), 5.);
        }
    }

    #[test]
    fn reduced_merge_rebuilds_moles_if_interpolation_exhausts_sum_tolerance() {
        let basis = Constituents::sources(&[0.016, 0.020, 0.019]);
        let policy = ParcelReduction {
            max_parcels_per_pipe: 1,
            mole_fraction_bin_width: 0.0001,
            protected_mole_fractions: Default::default(),
        };
        // Two legal inputs just inside the sum tolerance. Their direct
        // interpolation rounds one ulp outside it, as on the 1590 replay.
        let recipe = |x: [f64; 3]| {
            let mut fractions = [0.0; COMPONENT_COUNT];
            fractions[..3].copy_from_slice(&x);
            Composition::new(fractions).unwrap()
        };
        let a = recipe([0.11045, 0.170045, 0.7195050000009999]);
        let b = recipe([0.11045004300000001, 0.170045086, 0.7195048710009999]);
        let ma = basis.molar_mass_kg_mol(&a);
        let mb = basis.molar_mass_kg_mol(&b);
        let weight = (0.25 * ma) / (0.75 * mb + 0.25 * ma);
        let direct = Composition::new(std::array::from_fn(|i| {
            a.fractions()[i] + weight * (b.fractions()[i] - a.fractions()[i])
        }));
        assert!(matches!(direct, Err(CompositionError::InvalidSum(_))));
        for (m, old, added) in [(3.0, a, b), (1.0, b, a)] {
            let mut gas = BatchColumn::uniform(m, old).unwrap();
            gas.feed(
                End::Left,
                Batch::isothermal(4.0 - m, added),
                0.0,
                Some(&policy),
                None,
                &basis,
            )
            .unwrap();
            assert_eq!(masses(&gas), [4.0]);
            let merged = gas.at(End::Left).unwrap().composition;
            assert!(policy.same_class(&a, &merged));
            assert!((merged.fractions().iter().sum::<f64>() - 1.0).abs() <= 2.0 * f64::EPSILON);
            for (i, n) in gas.component_moles_in(&basis).into_iter().enumerate() {
                let expected = 3.0 * a.fractions()[i] / ma + b.fractions()[i] / mb;
                assert!((n - expected).abs() <= 8.0 * f64::EPSILON * expected);
            }
        }
    }

    #[test]
    fn identical_feed_keeps_the_stored_zero_sign_and_checks_overflow() {
        let mut fractions = *Composition::pure(Component::Methane).fractions();
        fractions[1] = -0.;
        let mut gas = BatchColumn::uniform(1., Composition::new(fractions).unwrap()).unwrap();
        let incoming = Batch::isothermal(f64::MAX, Composition::pure(Component::Methane));
        let mut feed = || {
            gas.feed(
                End::Left,
                incoming.clone(),
                0.,
                None,
                None,
                &Constituents::Gerg,
            )
        };
        assert!(!feed().unwrap());
        assert!(feed().is_err());
        let parcel = gas.at(End::Right).unwrap();
        assert_eq!(parcel.mass_kg, f64::MAX);
        assert!(parcel.composition.fractions()[1].is_sign_negative());
    }

    #[test]
    fn a_small_correction_changes_the_parcel_at_its_end() {
        let mut gas = column();
        gas.shift(End::Left, 0.5).unwrap();
        gas.shift(End::Right, -1.0).unwrap();
        assert_eq!(masses(&gas), [2.5, 2.0]);
    }

    #[test]
    fn a_correction_takes_whole_parcels_back_but_never_empties_the_pipe() {
        let mut gas = column();
        gas.shift(End::Left, -2.5).unwrap();
        assert_eq!(masses(&gas), [2.5]);
        assert!(gas.shift(End::Right, -2.5).is_err());
        assert!(column().shift(End::Left, f64::NAN).is_err());
    }
}
