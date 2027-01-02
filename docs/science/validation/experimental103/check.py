"""Recompute the Test 11 trigger decisions from the CLI and archived steel run."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from statistics import mean
import sys

HERE = Path(__file__).resolve().parent
TUBE = HERE.parent / "transient/e06/tube49"
sys.path.insert(0, str(TUBE / "mesures"))
from comparer import HORIZON_S, NAMES, model, require

PLAN = "f313474833b9b8672ab50e2d9b166c7752491b4094ea1e79991a6de50e4d0714"
MEASURED = "d5fa46fbf492c509a5d94f2fdee137d4bd00afd7e20b9ccac69169c24589861a"
STEEL = "75b472e8e598d1a08cf147867872b22b3f9785b905c44cd53cb9e34556c55609"
IDEAL = "6fe07aaeef33ee079ad5291f58279c394e93410cfbb6b21bf81207a620f33643"
STEP_MS = HORIZON_S * 1000 / 120
SCENARIOS = [(s, a) for s in (0, -1000, 1000) for a in (0, -0.6, 0.6, -1.2, 1.2)]
MODELS = ("ideal", "steel")


def sealed(path, expected):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == expected, f"Unexpected fingerprint for {path}")
    return raw


def inputs(binary):
    sealed(HERE / "protocol.md", PLAN)
    taps = json.loads(sealed(TUBE / "mesures/mesures.json", MEASURED))["channels"]
    archive = json.loads(sealed(TUBE / "paroi/resultats.json", STEEL))
    scores = json.loads(sealed(TUBE / "mesures/resultats.json", IDEAL))
    require(archive["observations_sha256"] == MEASURED, "Mismatched observations")
    steel = archive["steel_drops_bar"]
    reference, = (r for r in archive["cases"]
                  if (r["model"], r["cells"], r["layers"]) == ("acier", 2048, 32))
    require(list(taps) == list(steel) == NAMES, "Unexpected channel layout")
    ideal = {}
    for batch in (NAMES[:8], NAMES[8:]):
        simulation = model(binary, [taps[n]["distance_m"] for n in batch])
        for j, name in enumerate(batch):
            ideal[name] = [51.3 - p["pressures_pa_abs"][j] / 1e5
                           for p in simulation["samples"][70:]]
            observed = taps[name]["drops_bar"]
            require(all(len(observed[str(s)]) == 51 for s, _ in SCENARIOS), name)
            for series, recorded in (
                (ideal[name], scores["0"]["by_sensor"][name]["all"]["reflected_mae_bar"]),
                (steel[name], reference["by_sensor"][name]["total"]["mae_bar"]),
            ):
                mae = mean(abs(a-b) for a, b in zip(series, observed["0"], strict=True))
                require(abs(mae - recorded) <= 0.51e-6, f"Pressure score changed for {name}")
    return taps, ideal, steel


def trigger(drops, threshold, offset=0):
    """First latched sample rank, or None if absent on the available grid."""
    count = 0
    for rank, drop in enumerate(drops, 70):
        count = count + 1 if drop + offset >= threshold else 0
        if count == 3:
            return rank
    return None


def records(taps, ideal, steel):
    for name in NAMES:
        observed = taps[name]["drops_bar"]
        for level in range(5, 41, 5):
            yield dict(sensor=name, bar=level, ideal=trigger(ideal[name], level),
                       steel=trigger(steel[name], level),
                       observed=[trigger(observed[str(s)], level, a) for s, a in SCENARIOS])


def score(rows, key, scenario):
    pairs = [(r[key], r["observed"][scenario]) for r in rows]
    both = [(p, o) for p, o in pairs if p is not None and o is not None]
    delays = [p-o for p, o in both if min(p, o) > 72]
    return dict(both=len(both), neither=pairs.count((None, None)),
                predicted_only=sum(p is not None and o is None for p, o in pairs),
                observed_only=sum(p is None and o is not None for p, o in pairs),
                earliest=len(both)-len(delays), timed=len(delays),
                beyond_one=sum(abs(d) > 1 for d in delays),
                mae_ms=round(mean(map(abs, delays))*STEP_MS, 6) if delays else None,
                min_ms=round(min(delays)*STEP_MS, 6) if delays else None,
                max_ms=round(max(delays)*STEP_MS, 6) if delays else None)


def envelope(ranks, amplitude):
    selected = [r for r, (_, a) in zip(ranks, SCENARIOS, strict=True) if abs(a) <= amplitude]
    present = [v for v in selected if v is not None]
    return min(present, default=None), max(present) if len(present) == len(selected) else None


def sensitivity(rows, amplitude):
    limits = [envelope(r["observed"], amplitude) for r in rows]
    out = dict(amplitude_bar=amplitude, certain=sum(b is not None for a, b in limits),
               absent=sum(a is None for a, b in limits),
               ambiguous=sum(a is not None and b is None for a, b in limits))
    for key in MODELS:
        triples = [(r[key], lo, hi) for r, (lo, hi) in zip(rows, limits, strict=True)]
        timed = [(p, lo, hi) for p, lo, hi in triples
                 if p is not None and hi is not None and min(p, lo) > 72]
        out[key] = dict(predicted_only=sum(p is not None and lo is None for p, lo, hi in triples),
                        observed_only=sum(p is None and hi is not None for p, lo, hi in triples),
                        timed=len(timed), early=sum(p < lo-1 for p, lo, hi in timed),
                        late=sum(p > hi+1 for p, lo, hi in timed))
    return out


def evaluate(rows):
    cases = []
    for i, (shift, offset) in enumerate(SCENARIOS):
        case = dict(shift_us=shift, offset_bar=offset)
        counts = []
        for key in MODELS:
            s = case[key] = score(rows, key, i)
            counts.append(s["predicted_only"] + s["observed_only"])
        case["fewer_steel_disagreements"] = counts[1] < counts[0]
        cases.append(case)
    return dict(step_ms=round(STEP_MS, 9), scenarios=cases,
                sensitivity=[sensitivity(rows, x) for x in (0, 0.6, 1.2)], ranks=rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    result = evaluate(list(records(*inputs(args.binary.resolve()))))
    print(json.dumps(result, allow_nan=False))
