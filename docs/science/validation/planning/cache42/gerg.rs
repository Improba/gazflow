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

const LIMIT: usize = 4096;

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct Key {
    pressure: u64,
    temperature: u64,
}

#[derive(Default)]
struct Entries {
    states: HashMap<Key, EosState>,
    fifo: VecDeque<Key>,
    calls: u64,
    hits: u64,
}

pub(super) struct Memo {
    fractions: [u64; COMPONENT_COUNT],
    entries: Mutex<Entries>,
}

impl Memo {
    pub(super) fn new(composition: &Composition) -> Self {
        Self {
            fractions: composition.fractions().map(f64::to_bits),
            entries: Mutex::default(),
        }
    }

    pub(super) fn clear(&self) {
        *self.entries.lock().unwrap() = Entries::default();
    }

    pub(super) fn report(&self) -> serde_json::Value {
        let data = self.entries.lock().unwrap();
        serde_json::json!({"capacity": LIMIT, "calls":data.calls,
            "hits":data.hits, "entries":data.states.len()})
    }
}

impl Eos for Memo {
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
            let mut data = self.entries.lock().unwrap();
            data.calls += 1;
            if let Some(state) = data.states.get(&key).copied() {
                data.hits += 1;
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
