"""Cross-check E08 on the three pure-water trials, including both disputed ranges."""
import argparse
from decimal import Decimal as D
import json
from pathlib import Path

from diagnostic import Box, DIGESTS, audit, inversion, read

# Qureshi, Khraisheh & AlMomani (2020), Scientific Reports 10, 19463,
# https://doi.org/10.1038/s41598-020-76443-1, Table 3, CC BY 4.0.
# Transcribed by trial, temperature (K) then pressure (MPa), no additives.
TRIALS = (
    "287.12 11.40 285.85 9.66 283.67 7.52 281.15 5.76 277.25 3.87",
    "287.68 11.91 286.07 9.85 281.82 6.10 278.42 4.23",
    "287.48 11.92 286.09 9.86 282.02 6.13 278.46 4.24",
)


def observations(mode):
    for trial, raw in enumerate(TRIALS, 1):
        values = iter(map(D, raw.split()))
        for i, (t, p) in enumerate(zip(values, values, strict=True), 1):
            # Use explicit sensitivity assumptions, never fit them to the points.
            p *= 1000
            dp = {"reading": p / 1000, "span": D(20), "wide": p / 100}[mode]
            yield Box(f"Q{trial}", i, p, dp + 5, t, D("0.055"))


def check(data, mode):
    base = data[569][:15]
    windows = [c["pressure_window_pa_abs"] for c in audit(data)["conflicts"]]
    result = []
    for sample in observations(mode):
        lo, hi = sample.pressure
        entry = {"row": sample.label}
        result.append(entry)
        if lo < base[0].pressure[1] or hi > base[-1].pressure[0]:
            entry["outside"] = True
            continue
        left = max((x for x in base if x.pressure[1] <= lo), key=lambda x: x.p)
        right = min((x for x in base if x.pressure[0] >= hi), key=lambda x: x.p)
        center = next((a, b) for a, b in zip(base, base[1:]) if a.p <= sample.p <= b.p)
        a, b = center
        estimate = a.t + (sample.p - a.p) * (b.t - a.t) / (b.p - a.p)
        entry.update(
            outside=False,
            touches_mask=any(hi * 1000 >= low and lo * 1000 <= high for low, high in windows),
            enclosing_rows=[left.row, right.row],
            estimate_minus_observation_k=str((estimate - sample.t).quantize(D("0.000001"))),
            inversions={str(k): [v for x in rows if (v := inversion(sample, x))]
                        for k, rows in [(569, base), (446, data[446]), (1006, data[1006])]},
        )
    return result


def report(data):
    return {"source_sha256": DIGESTS, "doi": "10.1038/s41598-020-76443-1", "table": 3,
            "sensitivity": {name: check(data, name) for name in ("reading", "span", "wide")}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    print(json.dumps(report(read(parser.parse_args().cache)), indent=2, allow_nan=False))
