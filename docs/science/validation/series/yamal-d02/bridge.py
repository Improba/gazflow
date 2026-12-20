"""Exploratory pressure-only update across a missing flow packet."""
import json
from sys import stdin

import propagate as model
from math import isfinite, sqrt
import estimate as e


def infer(start, old, current):
    if 'q121' in current:
        return model.infer(start, old, current)
    # A missing flow packet is still a refusal. Estimate the hidden state
    # only for the next update. Do not mix a stale gauge with a fresh one.
    if not all(name in current and name in old for name in ('p0', 'p81', 'p121')):
        return model.infer(start, old, current)
    previous = start[2]
    targets = {k: previous[k]+current[k]-old[k] for k in ('p81', 'p121')}
    # Estimate the slope of a linear withdrawal by fitting two independent
    # pressure increments. No p40, to keep one redundantly observed section
    # out of this underdetermined update.
    def trial(value):
        return model.propagate(start, current['p0'], value, (0., 0.))
    outlet = previous['q121']
    for _ in range(3):
        base = trial(outlet)[0][2]
        perturbed = trial(outlet+1.)[0][2]
        slope = {k: perturbed[k]-base[k] for k in targets}
        denom = sum(v*v for v in slope.values())
        if denom < 1e-12:
            raise ValueError('no pressure sensitivity to withdrawal')
        outlet += sum(slope[k]*(v-base[k]) for k, v in targets.items()) / denom
    state, defect = trial(outlet)
    return state, {}, dict(status='pressure_only', balance_kg=defect,
                           estimated_outlet_kg_s=outlet, observed=sorted(targets))


def run(packets):
    state = None
    age = 0
    for i, sample in enumerate(packets):
        seen = sample["readings"]
        if (set(sample) != {"time_s","readings"} or sample["time_s"] != (i+1)*e.DT
                or any(type(v) not in (int,float) or not isfinite(v) or v <= 0 for v in seen.values())):
            raise ValueError("invalid observation packet")
        alarm = None
        if set(seen) == set(e.CHANNELS):
            alarm, _, clean, snapshot = e.screen(seen)
        elif i and set(seen) in (set(e.CHANNELS[:4]), set(e.CHANNELS[4:])):
            clean = seen
        else:
            raise ValueError("unknown sensors or incomplete first observation")
        age = 0 if "p0" in clean else age + e.DT
        if state is None:
            state = model.initial(snapshot[0])
            diagnostic = dict(status="initial", balance_kg=0.)
            targets = e.predict(snapshot, 0)["targets"]
        else:
            state, variances, diagnostic = infer(state, old, clean)
            targets = None
            if age <= e.DT and "q121" in clean:
                targets = {k:[state[2][k], 1.96*sqrt(variances[k]+e.FLOOR[k[0]]**2)]
                           for k in e.TARGETS}
        old = clean
        yield dict(time_s=sample["time_s"], alarm=alarm, targets=targets,
                   pressure_age_s=age, uncertain=True, diagnostics=diagnostic)


if __name__ == '__main__':
    for packet in run(map(json.loads, stdin)):
        print(json.dumps(packet, sort_keys=True, allow_nan=False), flush=True)
