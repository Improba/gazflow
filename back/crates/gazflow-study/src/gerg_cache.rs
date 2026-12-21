//! Bounded memoization of direct GERG states, local to one study.
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use gazflow_core::{
    gas::{
        composition::{COMPONENT_COUNT, Composition},
        eos::{Eos, EosError, EosSpecification, EosState, Gerg2008},
    },
    units::{Pressure, Temperature},
};

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct Key {
    pressure: u64,
    temperature: u64,
}

#[derive(Default)]
struct Entries {
    states: HashMap<Key, EosState>,
    fifo: VecDeque<Key>,
}

pub(super) struct DirectGerg<const LIMIT: usize> {
    fractions: [u64; COMPONENT_COUNT],
    entries: Mutex<Entries>,
}

impl<const LIMIT: usize> DirectGerg<LIMIT> {
    pub(super) fn new(composition: &Composition) -> Self {
        const { assert!(LIMIT > 0) };
        Self {
            fractions: composition.fractions().map(f64::to_bits),
            entries: Mutex::default(),
        }
    }
}

impl<const LIMIT: usize> Eos for DirectGerg<LIMIT> {
    fn specification(&self) -> Option<EosSpecification> {
        Gerg2008.specification()
    }

    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<EosState, EosError> {
        if composition.fractions().map(f64::to_bits) != self.fractions {
            return Gerg2008.evaluate(pressure, temperature, composition);
        }
        let key = Key {
            pressure: pressure.pascals().to_bits(),
            temperature: temperature.kelvin().to_bits(),
        };
        {
            let data = self.entries.lock().unwrap();
            if let Some(state) = data.states.get(&key).copied() {
                return Ok(state);
            }
        }
        // Never hold the lock during an inversion. Concurrent misses may
        // compute the same state but must not duplicate the FIFO entry.
        let state = Gerg2008.evaluate(pressure, temperature, composition)?;
        let mut data = self.entries.lock().unwrap();
        if !data.states.contains_key(&key) {
            if data.states.len() == LIMIT {
                let first = data.fifo.pop_front().unwrap();
                data.states.remove(&first);
            }
            data.fifo.push_back(key);
            data.states.insert(key, state);
        }
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gazflow_core::gas::composition::Preset;

    #[test]
    fn exact_keys_no_substitution_and_fifo_eviction() {
        let gas = Preset::MethanePur.composition();
        let other = Preset::H10.composition();
        let cache = DirectGerg::<2>::new(&gas);
        let point = |p, t, composition: &Composition| {
            let p = Pressure::from_pascals(p).unwrap();
            let t = Temperature::from_kelvin(t).unwrap();
            let direct = Gerg2008.evaluate(p, t, composition).unwrap();
            let cached = cache.evaluate(p, t, composition).unwrap();
            assert_eq!(cached, direct);
        };
        let p: f64 = 6_000_000.;
        let t: f64 = 288.15;
        assert_eq!(cache.specification(), Gerg2008.specification());
        point(p, t, &gas);
        point(p, t, &gas);
        point(p, t, &other);
        assert!(
            cache
                .evaluate(
                    Pressure::from_pascals(71e6).unwrap(),
                    Temperature::from_kelvin(t).unwrap(),
                    &gas
                )
                .is_err()
        );
        assert_eq!(cache.entries.lock().unwrap().states.len(), 1);
        point(f64::from_bits(p.to_bits() + 1), t, &gas);
        point(p, f64::from_bits(t.to_bits() + 1), &gas);
        let entries = cache.entries.lock().unwrap();
        assert_eq!(entries.states.len(), 2);
        assert_eq!(entries.fifo.len(), 2);
        assert!(!entries.states.contains_key(&Key {
            pressure: p.to_bits(),
            temperature: t.to_bits()
        }));
    }

    #[test]
    fn simultaneous_misses_keep_one_entry() {
        let gas = Preset::MethanePur.composition();
        let cache = DirectGerg::<2>::new(&gas);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    let p = Pressure::from_pascals(6e6).unwrap();
                    let t = Temperature::from_kelvin(288.15).unwrap();
                    for _ in 0..16 {
                        cache.evaluate(p, t, &gas).unwrap();
                    }
                });
            }
        });
        let entries = cache.entries.lock().unwrap();
        assert_eq!(entries.fifo.len(), 1);
        assert_eq!(entries.states.len(), 1);
    }
}
