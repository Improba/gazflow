"""Kastanidis, chapter 6, table 6.1. Independent of the SRD 156 replay."""
from dataclasses import replace
from itertools import product
import json

import confrontation as trial

# Table order: z(CH4), absolute MPa, K, y(CO2) in mol%.
MEASUREMENTS = (
    (0.7190, 8.60, 285.6, 23.86),
    (0.7383, 12.55, 289.2, 24.92),
    (0.7449, 4.01, 278.7, 21.00),
    (0.7449, 3.60, 277.7, 20.04),
    (0.7410, 9.18, 286.2, 20.38),
    (0.7372, 5.21, 281.5, 21.18),
    (0.7449, 3.46, 277.3, 16.76),
    (0.7449, 3.53, 277.4, 16.54),
    (0.7449, 2.96, 275.7, 16.04),
    (0.7449, 2.74, 274.6, 15.66),
    (0.7449, 2.63, 274.3, 14.04),
    (0.7423, 4.61, 279.7, 13.58),
    (0.7506, 3.27, 276.4, 13.95),
    (0.7449, 3.92, 277.6, 10.67),
    (0.7449, 3.65, 276.6, 9.79),
)


def run():
    actual, substituted = [], []
    for i, (z, p, t, y) in enumerate(MEASUREMENTS, 1):
        x = trial.old.Point(i, t, 0.1, p*1000, 20, y/100)
        measured = trial.evaluate("6.1", x, None)
        feed = trial.evaluate("6.1", replace(x, y=1-z), None)
        if "excluded" not in measured:
            for method in trial.METHODS:
                corners = [trial.pressure(method, tx, yx) - px for tx, yx, px in product(
                    (t-x.dt, t+x.dt), (x.y-0.005, x.y+0.005), (x.p-x.dp, x.p+x.dp))]
                measured[method]["corners_kpa"] = [min(corners), max(corners)]
        actual.append(measured)
        substituted.append(feed)
    return trial.old.rounded({
        name: {"mixture": trial.summarize(rows, "mixture"), "rows": rows}
        for name, rows in (("equilibrium", actual), ("feed_substitution", substituted))})


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, sort_keys=True, allow_nan=False))
