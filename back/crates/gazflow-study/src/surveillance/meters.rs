//! A separate, non-authoritative continuity check when a register is unavailable.
//! Never feed these observations or streaks back into the R14 detector.

use super::{Assessment, Checks, MINUTE, Reading, RegisterCheck, thresholds};
use crate::incidents::Balance;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) struct Sample {
    pub flows: [Reading; 3],
    pub stocks: [Reading; 2],
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct History {
    stocks: Option<[Reading; 2]>,
    streaks: [u32; 2],
}

// The middle meter cancels in the whole-pipe balance. Never include its
// uncertainty twice or infer a net deficit from one local deficit alone.
fn balance(inlet: Reading, outlet: Reading, changes: &[(Reading, Reading)]) -> Balance {
    let seconds = MINUTE as f64 / 1000.;
    let mut residual = inlet.value - outlet.value;
    let mut width = inlet.bound + outlet.bound;
    for (before, after) in changes {
        residual -= (after.value - before.value) / seconds;
        width += (before.bound + after.bound) / seconds;
    }
    Balance {
        residual_kg_s: residual,
        half_width_kg_s: width,
    }
}

impl History {
    pub(super) fn observe(
        &mut self,
        sample: Option<Sample>,
        assessment: &Assessment,
        checks: &Checks,
        previous: Option<&Checks>,
    ) -> BTreeMap<String, Balance> {
        let mut signals = BTreeMap::new();
        let Some(now) = sample else {
            *self = Self::default();
            return signals;
        };
        let Some(before) = self.stocks.replace(now.stocks) else {
            return signals;
        };
        let [entry, middle, exit] = now.flows;
        let changes = [(before[0], now.stocks[0]), (before[1], now.stocks[1])];
        let global = balance(entry, exit, &changes);
        let local = [
            balance(entry, middle, &changes[..1]),
            balance(middle, exit, &changes[1..]),
        ];
        let policy = thresholds();
        let guard = policy.balance_guard_kg_s;
        if local.iter().chain([&global]).any(|b| {
            !(b.residual_kg_s.abs() + b.half_width_kg_s + guard).is_finite()
                || b.residual_kg_s + b.half_width_kg_s < 0.
        }) || global.residual_kg_s - global.half_width_kg_s <= guard
        {
            self.streaks = [0; 2];
            return signals;
        }

        for (i, section, ports) in [
            (0, "up", ["entry", "middle"]),
            (1, "down", ["middle", "exit"]),
        ] {
            let b = local[i];
            if b.residual_kg_s - b.half_width_kg_s <= guard {
                self.streaks[i] = 0;
                continue;
            }
            self.streaks[i] = self.streaks[i].saturating_add(1);
            // After a reset, the register may already be back in service.
            // R14 still lacks the previous section sample for this interval.
            let outage = [Some(checks), previous].into_iter().flatten().any(|c| {
                ports
                    .iter()
                    .any(|p| c.get(*p) == Some(&RegisterCheck::Unavailable))
            });
            if self.streaks[i] >= policy.confirmation_samples
                && outage
                && assessment
                    .unobservable_sections
                    .iter()
                    .any(|id| id == section)
            {
                signals.insert(section.into(), b);
            }
        }
        signals
    }
}
