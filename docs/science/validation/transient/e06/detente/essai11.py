"""Confrontation exploratoire des délais entre capteurs, sans calage de la détente."""

from argparse import ArgumentParser
from hashlib import sha256
from itertools import islice, pairwise
import json
from math import fsum, isfinite
from pathlib import Path
from statistics import median
import sys
from zipfile import ZipFile, BadZipFile
from xml.etree import ElementTree as ET

from detente import nitrogen, require

HERE = Path(__file__).resolve().parent
PROTOCOL = "16cd61c5e3785be0d48a832f96fe029d66347b12aa1dfca4f55ff14864346bb8"
NAMES = ("PT201", "PT202", "PT203", "PT204", "PT205")
DROPS_BAR = (2, 5, 10, 15, 20)


def read(path):
    sys.path.insert(0, str(HERE.parent / "azote"))
    import audit
    seals = audit.sealed_hashes(path)
    with ZipFile(path) as book:
        layout, strings = audit.workbook_layout(book)
        info = dict(audit.read_rows(book, layout["Overview"], strings))
        spec = dict(audit.read_rows(book, layout["Specifications"], strings))
        clocks, locations, metadata = audit.specifications(spec, info)
        require(set(NAMES) <= set(clocks["tPT"]), "mauvaise horloge")
        positions = [locations[name]["actual_10_c_m"] for name in NAMES]
        rows = audit.read_rows(book, layout["Data"], strings)
        headers = dict(islice(rows, 3))
        cols = audit.bind_columns(headers[1], headers[3], clocks)
        times = []
        values = {name: [] for name in NAMES}
        for expected, (index, row) in enumerate(islice(rows, 8000), 4):
            t = audit.time_us(row[cols["tPT"]])
            require(index == expected, "ligne manquante")
            if times:
                require(8 <= t - times[-1] <= 11, "cadence incompatible")
            if t > 20_000:
                break
            times.append(t)
            for name in NAMES:
                values[name].append(row[cols[name]])
        require(times[0] <= -45_000 and times[-1] >= 19_989, "série trop courte")
    return dict(doi=audit.SOURCE_DOI, hashes=seals, metadata=metadata,
                window_us=[times[0], times[-1]], samples_per_channel=len(times)), positions, times, values


def passage(times, drops, level):
    """Premier contact ≥ niveau sur la chute, sans lisser les retours."""
    require(len(times) == len(drops) >= 2 and drops[0] < level, "passage non encadrable")
    require(all(isfinite(d) for d in drops) and all(t < u for t, u in pairwise(times)),
            "données incompatibles")
    for i, (a, b) in enumerate(pairwise(drops)):
        if a < level <= b:
            t, u = times[i:i+2]
            return dict(times_us=[t, u], drops_bar=[a, b],
                        interpolated_us=t + (u-t)*(level-a)/(b-a),
                        returns=sum(p >= level > q for p, q in pairwise(drops[i+1:])))
    return None


def arrival(times, values, level):
    baseline = median(p for t, p in zip(times, values, strict=True) if -45_000 <= t <= -5000)
    start = sum(t <= -5000 for t in times) - 1
    times = times[start:]
    drops = [baseline - p for p in values[start:]]
    found = passage(times, drops, level)
    if found is None:
        return None
    low = passage(times, drops, level - 1.2)
    high = passage(times, drops, level + 1.2)
    found["baseline_bar"] = baseline
    found["sensitivity_us"] = ([low["times_us"][0], high["times_us"][1]]
                               if low and high else None)
    return found


def fit(xs, rows):
    """Régression t(x) avec ordonnée à l'origine libre et propagation des bornes."""
    require(len(xs) == len(rows) == 5 and all(x < y for x, y in pairwise(xs)),
            "cinq positions croissantes requises")
    if any(row is None for row in rows):
        return dict(status="missing_crossing")
    ts = [row["interpolated_us"] for row in rows]
    if not all(t < u for t, u in pairwise(ts)):
        return dict(status="unordered_crossings")
    x0 = fsum(xs) / len(xs)
    t0 = fsum(ts) / len(ts)
    denom = fsum((x-x0)**2 for x in xs)
    weights = [(x-x0)/denom for x in xs]
    slope = fsum(w*(t-t0) for w, t in zip(weights, ts))
    residual = max(abs(t-t0-slope*(x-x0)) for t, x in zip(ts, xs))
    intervals = [row["sensitivity_us"] for row in rows]
    bounds = None
    if all(intervals):
        terms = [(w*(a-t0), w*(b-t0)) for w, (a, b) in zip(weights, intervals)]
        lo = fsum(min(pair) for pair in terms)
        hi = fsum(max(pair) for pair in terms)
        if lo > 0:
            bounds = [1e6 / hi, 1e6 / lo]
    return dict(status="descriptive", delay_us=ts[-1]-ts[0], speed_m_s=1e6/slope,
                max_fit_residual_us=residual, sensitivity_m_s=bounds)


def compare(path):
    digest = sha256((HERE/"protocole.md").read_bytes().replace(b"\r\n", b"\n")).hexdigest()
    require(digest == PROTOCOL, "protocole modifié")
    original, xs, times, values = read(path)
    cases = []
    for drop in DROPS_BAR:
        entries = {name: arrival(times, values[name], drop) for name in NAMES}
        observed = fit(xs, list(entries.values()))
        models = []
        for p0 in (5.13e6, 5.23e6):
            fan = nitrogen(p0)
            ts = [fan.first(x, p0 - drop*1e5) for x in xs]
            require(all(t is not None and 0 < t <= .020 for t in ts), "passage idéal hors fenêtre")
            delay = 1e6 * (ts[-1] - ts[0])
            speed = 1e6 * (xs[-1] - xs[0]) / delay
            predicted = dict(initial_pa=p0, delay_us=delay, speed_m_s=speed)
            if observed["status"] == "descriptive":
                predicted["minus_observed_delay_us"] = delay-observed["delay_us"]
                predicted["minus_observed_speed_m_s"] = speed-observed["speed_m_s"]
            models.append(predicted)
        cases.append(dict(drop_bar=drop, arrivals=entries, observed=observed, ideal=models))
    return dict(schema="gazflow-e06-detente-essai11/v1", status="exploratory_only",
                protocol_sha256=digest, source=original, positions_m=dict(zip(NAMES, xs)),
                cases=cases)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("workbook", type=Path)
    try:
        result = compare(parser.parse_args().workbook)
        print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    except (ValueError, KeyError, TypeError, ArithmeticError, OSError, BadZipFile, ET.ParseError) as err:
        print(json.dumps(dict(status="refused", reason=str(err)), ensure_ascii=False), file=sys.stderr)
        raise SystemExit(2)
