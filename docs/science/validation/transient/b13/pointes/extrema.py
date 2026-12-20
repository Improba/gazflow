"""Mesure ce que masque un relevé horaire du seul dump D14 à 75 s."""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path

P, Q, M = "pressure_pa_abs", "mass_flow_kg_s", "linepack_kg"
FINE, HOUR, DAY = 75, 3600, 86400
STRIDE = HOUR // FINE


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Clé JSON dupliquée")
    return result


def finite(x):
    return type(x) in (float, int) and math.isfinite(x)


def validate(samples):
    if not isinstance(samples, list) or len(samples) not in (DAY // FINE, DAY // FINE + 1):
        raise ValueError("Journée D14 incomplète ou mauvais pas")
    first = 0 if len(samples) == DAY // FINE + 1 else FINE
    ids = {}
    for t, s in zip(range(first, DAY + 1, FINE), samples, strict=True):
        if not isinstance(s, dict) or not finite(s.get("time_s")) or s["time_s"] != t:
            raise ValueError(f"Grille invalide, instant attendu {t} s")
        if not finite(s.get(M)) or s[M] <= 0:
            raise ValueError(f"Stock invalide à {t} s")
        for field, n in ((P, 135), (Q, 170)):
            values = s.get(field)
            if (not isinstance(values, dict) or len(values) != n
                    or any(not isinstance(k, str) or not k.strip() for k in values)
                    or values.keys() != ids.setdefault(field, values.keys())
                    or any(not finite(x) or (field == P and x <= 0) for x in values.values())):
                raise ValueError(f"{field} invalide à {t} s")
    return first


def window(series, i, start):
    block = series[i:i + STRIDE + 1]
    left, right = block[0], block[-1]
    low, high = min(block), max(block)
    below, above = min(left, right) - low, high - max(left, right)
    if not finite(below) or not finite(above):
        raise ValueError("Amplitude hors domaine numérique")
    return dict(start_s=start, end_s=start + HOUR, left=left, right=right,
                min=low, min_s=start + FINE * block.index(low), below=below,
                max=high, max_s=start + FINE * block.index(high), above=above)


def aggregate(rows):
    # Une ligne par couple (identifiant, intervalle). Une seule ligne peut cacher les deux bornes.
    n_min = sum(w["below"] > 0 for w in rows)
    n_max = sum(w["above"] > 0 for w in rows)
    hit = [w for w in rows if w["below"] or w["above"]]
    peaks = {}
    for side, field in (("below", "min"), ("above", "max")):
        w = max(rows, key=lambda row: row[side])
        peaks[side] = (dict(id=w["id"], excess=w[side], time_s=w[field + "_s"],
                            value=w[field], start_s=w["start_s"], end_s=w["end_s"],
                            left=w["left"], right=w["right"]) if w[side] else None)
    starts = sorted({w["start_s"] for w in hit})
    return dict(pairs=len(rows), masked_min=n_min, masked_max=n_max,
                masked_fraction=(n_min + n_max) / (2 * len(rows)),
                affected_pairs=len(hit), affected_ids=len({w["id"] for w in hit}),
                affected_intervals=len(starts), affected_starts_s=starts,
                peaks=peaks, worst=max(filter(None, peaks.values()),
                                      key=lambda peak: peak["excess"], default=None))


def audit(samples, by_id=False, csv_stream=None):
    first = validate(samples)
    start = HOUR if first else 0
    report = dict(step_s=FINE, start_s=start, end_s=DAY, first_hour_excluded=bool(first),
                  intervals=(DAY - start) // HOUR, fields={})
    writer = None
    all_starts = set()
    for field in (P, Q, M):
        rows, details = [], {}
        for key in (["network"] if field == M else sorted(samples[0][field])):
            series = [s[field] if field == M else s[field][key] for s in samples]
            windows = [dict(id=key, **window(series, (t - first) // FINE, t))
                       for t in range(start, DAY, HOUR)]
            if csv_stream is not None:
                if writer is None:
                    writer = csv.DictWriter(csv_stream, ["field", *windows[0]])
                    writer.writeheader()
                writer.writerows(dict(field=field, **w) for w in windows)
            rows.extend(windows)
            if by_id:
                details[key] = aggregate(windows)
        summary = aggregate(rows)
        if by_id:
            summary["by_id"] = details
        report["fields"][field] = summary
        all_starts.update(summary["affected_starts_s"])
    report["affected_intervals"] = len(all_starts)
    report["affected_starts_s"] = sorted(all_starts)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path, help="fine.samples.json")
    parser.add_argument("--initial", type=Path, help="Objet JSON à t=0 si absent du dump")
    parser.add_argument("--by-id", action="store_true", help="Détails par identifiant dans le JSON")
    parser.add_argument("--windows", type=Path, help="Nouveau CSV de toutes les fenêtres")
    args = parser.parse_args()
    try:
        raw = args.samples.read_bytes()
        samples = json.loads(raw, object_pairs_hook=unique)
        hashes = {"samples_sha256": hashlib.sha256(raw).hexdigest()}
        if args.initial:
            raw = args.initial.read_bytes()
            hashes["initial_sha256"] = hashlib.sha256(raw).hexdigest()
            if not isinstance(samples, list) or len(samples) != DAY // FINE:
                raise ValueError("Initial séparé incompatible avec le dump")
            samples.insert(0, json.loads(raw, object_pairs_hook=unique))
        if args.windows:
            validate(samples)
            with args.windows.open("x", encoding="utf-8", newline="") as out:
                report = audit(samples, args.by_id, out)
        else:
            report = audit(samples, args.by_id)
        print(json.dumps({**hashes, **report}, indent=2, allow_nan=False))
    except (OSError, ValueError, OverflowError) as err:
        parser.error(str(err))


if __name__ == "__main__":
    main()
