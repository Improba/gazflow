"""Premier passage jusqu'à +170 ms, sur les onze autres voies intérieures."""

from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from itertools import islice, pairwise
import json
from pathlib import Path
from statistics import mean, median
import sys
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parent.parent / "azote"))
import audit
from essai11 import DROPS_BAR, passage, require

PROTOCOL = "1bc1026ae4d4779b3cf122b6e4e2894374d8832d54d47e154f1f227b13bc3892"
NAMES = ["PT201"] + [f"PT{i}" for i in range(206, 217)]


def sealed(path, expected):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == expected, str(path))
    return data


def extract(path):
    seals = audit.sealed_hashes(path)
    with ZipFile(path) as book:
        layout, strings = audit.workbook_layout(book)
        info = dict(audit.read_rows(book, layout["Overview"], strings))
        spec = dict(audit.read_rows(book, layout["Specifications"], strings))
        clocks, locations, metadata = audit.specifications(spec, info)
        require(set(NAMES) <= set(clocks["tPT"]), "horloge")
        positions = [locations[k]["actual_10_c_m"] for k in NAMES]
        require(all(0 < x < y <= metadata["tube_actual_10_c_m"]
                    for x, y in pairwise(positions)), "positions")
        rows = audit.read_rows(book, layout["Data"], strings)
        headers = dict(islice(rows, 3))
        cols = audit.bind_columns(headers[1], headers[3], clocks)
        times = []
        values = {k: [] for k in NAMES}
        for expected, (index, row) in enumerate(rows, 4):
            t = audit.time_us(row[cols["tPT"]])
            require(index == expected, "ligne manquante")
            if times:
                require(8 <= t - times[-1] <= 11, "cadence")
            if t > 170_000:
                break
            times.append(t)
            for k in NAMES:
                values[k].append(row[cols[k]])
        require(times[0] <= -45_000 and 169_989 <= times[-1] <= 170_000, "fenêtre")
    return dict(doi=audit.SOURCE_DOI, hashes=seals, metadata=metadata,
                window_us=[times[0], times[-1]], samples_per_channel=len(times),
                protocol_sha256=PROTOCOL), dict(zip(NAMES, positions)), times, values


def crossings(times, values):
    baseline = median(p for t, p in zip(times, values, strict=True)
                      if -45_000 <= t <= -5000)
    start = sum(t <= -5000 for t in times) - 1
    t = times[start:]
    drops = [baseline - p for p in values[start:]]
    levels = []
    for level in DROPS_BAR:
        lo, hit, hi = (passage(t, drops, level + delta) for delta in (-1.2, 0, 1.2))
        levels.append(dict(
            drop_bar=level,
            time_us=hit["interpolated_us"] if hit else None,
            bracket_us=hit["times_us"] if hit else None,
            returns=hit["returns"] if hit else None,
            sensitivity_us=[lo["times_us"][0] if lo else t[-1],
                            hi["times_us"][1] if hi else None],
        ))
    return dict(baseline_bar=baseline, levels=levels)


def compare(reference, target, delay, end):
    origin = reference["time_us"]
    cutoff = end - origin
    observed = target["time_us"]
    require(cutoff > 0 and delay > 0 and
            (observed is None or origin < observed <= end), "délai incompatible")
    low = target["sensitivity_us"][0] - reference["sensitivity_us"][1]
    high = target["sensitivity_us"][1]
    if high is not None:
        high -= reference["sensitivity_us"][0]
    if observed is None:
        kind = "both_censored" if delay > cutoff else "observation_censored"
    else:
        kind = "model_censored" if delay > cutoff else "paired"
    delta = min(delay, cutoff) - (observed - origin if observed is not None else cutoff)
    return dict(kind=kind, difference_us=delta, early=delay <= cutoff and delay < low,
                late=high is not None and min(delay, cutoff) > high)


def evaluate(source, positions, data):
    models = json.loads(sealed(
        HERE.parent / "gaz_reel.json",
        "0cea234b0a6eec1d0413290a3b2d569e948e0b4c17b4c48faf2dc7e8458ba66a"))
    prior = json.loads(sealed(
        HERE.parent / "confrontation.json",
        "7175214e0d3246358c59a9db1a52a73b6313b4c2db4fb3e2364f8fb7e5e607cc"))
    require(source["metadata"] == prior["source"]["metadata"] and
            positions["PT201"] == prior["positions_m"]["PT201"], "référence")
    references = data["PT201"]["levels"]
    for entry, case in zip(references, prior["cases"], strict=True):
        anchor = case["arrivals"]["PT201"]
        require(entry["time_us"] == anchor["interpolated_us"] and
                entry["sensitivity_us"] == anchor["sensitivity_us"], "origine du délai")
    length = source["metadata"]["tube_actual_10_c_m"]
    end = source["window_us"][1]
    report = []
    for model in models["results"]:
        results = []
        for i, (origin, level) in enumerate(zip(references, model["rows"], strict=True)):
            require(origin["drop_bar"] == level["drop_bar"], "niveau")
            slowness = 1e6 / level["speed_m_s"]
            duration = end - origin["time_us"] + positions["PT201"] * slowness
            require(duration < length * 1e6 / model["head_m_s"], "réflexion possible")
            for name in NAMES[1:]:
                delay = (positions[name] - positions["PT201"]) * slowness
                results.append(compare(origin, data[name]["levels"][i], delay, end))
        paired = [r["difference_us"] for r in results if r["kind"] == "paired"]
        report.append(dict(
            law=model["law"], initial_pa=model["initial_pa"],
            counts=dict(Counter(r["kind"] for r in results)),
            clipped_mae_us=mean(abs(r["difference_us"]) for r in results),
            paired_mae_us=mean(map(abs, paired)) if paired else None,
            paired_bias_us=mean(paired) if paired else None,
            before_lower=sum(r["early"] for r in results),
            after_upper=sum(r["late"] for r in results),
        ))
    return report


def calculate(path):
    sealed(HERE / "protocole.md", PROTOCOL)
    source, positions, times, values = extract(path)
    data = {k: crossings(times, values[k]) for k in NAMES}
    return dict(source=source, positions_m=positions, summary=evaluate(source, positions, data),
                observations=data)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("workbook", type=Path)
    print(json.dumps(calculate(parser.parse_args().workbook), indent=2, allow_nan=False,
                     ensure_ascii=False))
