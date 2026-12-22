"""Lecture sans ajustement de l'essai N2 11, selon protocole.md."""
from bisect import bisect_left, bisect_right
from itertools import islice, pairwise
import json
from math import sqrt
from pathlib import Path
from statistics import median
import sys
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "azote"))
import audit

NAMES = [f"PT{i}" for i in range(201, 217)]
L = 61.654
HORIZON_S = (6/5)**3 * L / sqrt(1.4 * 8.31446261815324 / 0.0280134 * 283.15)


def read(path):
    hashes = audit.sealed_hashes(path)
    with ZipFile(path) as book:
        layout, strings = audit.workbook_layout(book)
        info = dict(audit.read_rows(book, layout["Overview"], strings))
        spec = dict(audit.read_rows(book, layout["Specifications"], strings))
        clocks, locations, metadata = audit.specifications(spec, info)
        if set(NAMES) != set(clocks["tPT"]) or metadata["tube_actual_10_c_m"] != L:
            raise ValueError("Capteurs ou longueur inattendus")
        positions = [locations[k]["actual_10_c_m"] for k in NAMES]
        if not all(0 < x < y <= L for x, y in pairwise(positions)):
            raise ValueError("Distances non ordonnées")
        rows = audit.read_rows(book, layout["Data"], strings)
        headers = dict(islice(rows, 3))
        cols = audit.bind_columns(headers[1], headers[3], clocks)
        times = []
        values = {k: [] for k in NAMES}
        for expected, (index, row) in enumerate(rows, 4):
            t = audit.time_us(row[cols["tPT"]])
            if index != expected or (times and not 8 <= t-times[-1] <= 11):
                raise ValueError("Échantillon manquant ou cadence incohérente")
            times.append(t)
            for k in NAMES:
                values[k].append(row[cols[k]])
            if t > HORIZON_S * 1e6 + 1100:
                break
    if not times or times[0] > -45000 or times[-1] <= HORIZON_S * 1e6 + 1100:
        raise ValueError("Fenêtre incomplète")
    def centre(k, lo, hi):
        return median(values[k][bisect_left(times, lo):bisect_right(times, hi)])
    channels = {}
    for k, x in zip(NAMES, positions, strict=True):
        base = centre(k, -45000, -5000)
        drops = {}
        for offset in (-1000, 0, 1000):
            dates = [i/120 * HORIZON_S * 1e6 + offset for i in range(70, 121)]
            drops[str(offset)] = [round(base-centre(k, t-100, t+100), 9) for t in dates]
        channels[k] = dict(distance_m=x, baseline_bar=base, drops_bar=drops)
    return dict(doi=audit.SOURCE_DOI, hashes=hashes, metadata=metadata,
                window_us=[times[0], times[-1]], count=len(times), channels=channels)


if __name__ == "__main__":
    print(json.dumps(read(Path(sys.argv[1])), ensure_ascii=False, indent=2, allow_nan=False))
