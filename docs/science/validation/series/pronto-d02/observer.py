#!/usr/bin/env python3
"""Rejeu de capteurs PRONTO masqués, avec état causal et évaluateur séparé."""

import argparse
import csv
import hashlib
import json
import math
import sys
from datetime import datetime, timedelta
from decimal import Decimal
from pathlib import Path
from statistics import median

VISIBLE = ("PT417", "PT408", "PT403", "FT404", "FT102", "FT104")
HIDDEN = ("PT312", "FT302", "FT305")
INPUTS = tuple(tag + "/OUT.CV" for tag in VISIBLE + HIDDEN)
WARMUP = 120
FIT_END = 9001
CAL_START = 9060
ALPHAS = tuple(math.exp(-1 / seconds) for seconds in (5, 30))


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def verify(path, expected):
    raw = Path(path).read_bytes()
    if sha(raw) != expected:
        raise ValueError(f"Empreinte refusée : {path}")
    return raw


def identity():
    return {f"sha256_{name}": sha(Path(__file__).with_name(name).read_bytes())
            for name in ("protocole.md", "observer.py", "pronto_zip.py")}


def write(path, value):
    with Path(path).open("x", encoding="utf-8") as out:
        json.dump(value, out, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        out.write("\n")


def wall_time(value):
    fields = value.strip().split()
    if len(fields) not in (2, 3):
        raise ValueError(f"Horodatage PRONTO inattendu : {value!r}")
    day, clock = fields[:2]
    if len(fields) == 3:
        suffix = fields[2].upper()
        if suffix not in ("AM", "PM"):
            raise ValueError(f"Horodatage PRONTO inattendu : {value!r}")
        if int(clock.split(":")[0]) <= 12:
            clock = datetime.strptime(clock + " " + suffix, "%I:%M:%S %p").strftime("%H:%M:%S")
    fmt = "%m/%d/%Y %H:%M:%S" if clock.count(":") == 2 else "%m/%d/%Y %H:%M"
    return datetime.strptime(f"{day} {clock}", fmt), clock.count(":") == 2


def check_time(label, expected):
    if "/" in label:
        date, seconds = wall_time(label)
        if date == (expected if seconds else expected.replace(second=0)):
            return "secondes" if seconds else "minutes"
    else:
        serial = Decimal(label)
        seconds = Decimal(int((expected - datetime(1899, 12, 30)).total_seconds()))
        if serial.is_finite() and abs(serial * 86400 - seconds) <= Decimal("0.5"):
            return "serial"
    raise ValueError(f"Horloge discontinue : {label!r}, attendu {expected}")


def read_process(path):
    rows = []
    minute_labels = 0
    serial_labels = 0
    path = Path(path)
    with path.open("rb") as header_bytes:
        has_utf8_bom = header_bytes.read(3) == b"\xef\xbb\xbf"
    encoding = "utf-8-sig" if has_utf8_bom else "latin-1"
    with path.open(encoding=encoding, newline="") as source:
        reader = csv.reader(source)
        header, tags, descriptions = next(reader), next(reader), next(reader)
        if (header[0] != "Start Time" or header[2] != "End Time" or "Interval" not in header
                or header[header.index("Interval") + 1] != "1s" or descriptions[0] != "TIMESTAMP"):
            raise ValueError("En-tête SCADA incompatible")
        start, _ = wall_time(header[1])
        end, _ = wall_time(header[3])
        indices = []
        for tag in INPUTS:
            if tags.count(tag) != 1:
                raise ValueError(f"Voie inexistante ou ambiguë : {tag}")
            indices.append(tags.index(tag))
        for i, record in enumerate(reader):
            expected = start + timedelta(seconds=i)
            if len(record) != len(tags):
                raise ValueError(f"Largeur de ligne inattendue à l'indice {i}")
            representation = check_time(record[0], expected)
            minute_labels += representation == "minutes"
            serial_labels += representation == "serial"
            values = [float(record[index]) for index in indices]
            if not all(map(math.isfinite, values)):
                raise ValueError(f"Mesure non finie à l'indice {i}")
            rows.append((values[:len(VISIBLE)], values[len(VISIBLE):]))
    if start + timedelta(seconds=len(rows) - 1) != end:
        raise ValueError("Borne finale incompatible avec la longueur et le pas déclarés")
    return rows, {"debut": start.isoformat(), "fin": end.isoformat(), "lignes": len(rows),
                  "dates_a_la_minute": minute_labels, "dates_excel": serial_labels,
                  "sha256": sha(path.read_bytes())}


def dynamic(inputs):
    memories = [inputs[0]] * len(ALPHAS)
    for values in inputs:
        if len(values) != len(VISIBLE) or not all(map(math.isfinite, values)):
            raise ValueError("Entrées masquées incompatibles")
        memories = [[alpha * old + (1 - alpha) * current
                     for old, current in zip(memory, values, strict=True)]
                    for alpha, memory in zip(ALPHAS, memories, strict=True)]
        yield [*values, *memories[0], *memories[1]]


def normalized(values, center, scale):
    return [1, *((value - mean) / sigma for value, mean, sigma in zip(values, center, scale, strict=True))]


def solve(matrix, column):
    rows = [list(row) + [entry] for row, entry in zip(matrix, column, strict=True)]
    size = len(rows)
    for i in range(size):
        pivot = max(range(i, size), key=lambda index: abs(rows[index][i]))
        rows[i], rows[pivot] = rows[pivot], rows[i]
        divisor = rows[i][i]
        if divisor == 0:
            raise ValueError("Ajustement singulier")
        rows[i] = [value / divisor for value in rows[i]]
        for k, row in enumerate(rows):
            if k != i:
                factor = row[i]
                rows[k] = [value - factor * other for value, other in zip(row, rows[i], strict=True)]
    return [row[-1] for row in rows]


def fit(rows, labels):
    axes = list(zip(*rows, strict=True))
    count = len(rows)
    means = [math.fsum(axis) / count for axis in axes]
    scales = [math.sqrt(math.fsum((value - avg) ** 2 for value in axis) / count)
              for axis, avg in zip(axes, means, strict=True)]
    if any(scale == 0 for scale in scales):
        raise ValueError("Mesure visible constante pendant l'ajustement")
    columns = list(zip(*(normalized(row, means, scales) for row in rows), strict=True))
    gram = [[math.fsum(a * b for a, b in zip(left, right, strict=True)) + (0.001 * count if i == j and i else 0)
             for j, right in enumerate(columns)] for i, left in enumerate(columns)]
    coefficients = []
    for target in zip(*labels, strict=True):
        rhs = [math.fsum(a * b for a, b in zip(column, target, strict=True)) for column in columns]
        coefficients.append(solve(gram, rhs))
    return {"centres": means, "echelles": scales, "coefficients": coefficients}


def evaluate_fit(model, values):
    basis = normalized(values, model["centres"], model["echelles"])
    return [math.fsum(a * b for a, b in zip(c, basis, strict=True)) for c in model["coefficients"]]


def quantile(values, numerator, denominator):
    rank = (numerator * len(values) + denominator - 1) // denominator
    return sorted(values)[rank - 1]


def width(values):
    if len(values) < 30:
        raise ValueError("Moins de 30 résidus de calibration")
    rank = (9 * (len(values) + 1) + 9) // 10
    return sorted(map(abs, values))[rank - 1]


def score_series(indices, target, forecast, halfwidth):
    errors = [forecast[i] - target[i] for i in indices]
    n = len(errors)
    covered = sum(abs(error) <= halfwidth for error in errors)
    return {"n": n, "mae": math.fsum(map(abs, errors)) / n if n else None,
            "biais": math.fsum(errors) / n if n else None,
            "p95": quantile(list(map(abs, errors)), 95, 100) if n else None,
            "demi_largeur": halfwidth, "couvertes": covered,
            "couverture": covered / n if n else None}


def split(rows):
    return [inputs for inputs, _ in rows], [labels for _, labels in rows]


def calibrate(rows):
    calibration_x, calibration_y = split(rows[CAL_START:])
    fit_x, fit_y = split(rows[:FIT_END])
    if min(len(fit_x), len(calibration_x)) <= WARMUP + 30:
        raise ValueError("Blocs de développement trop courts")
    basis = {"instantane": fit_x, "dynamique": list(dynamic(fit_x))}
    cal_basis = {"instantane": calibration_x, "dynamique": list(dynamic(calibration_x))}
    models = {}
    for kind in basis:
        model = fit(basis[kind][WARMUP:], fit_y[WARMUP:])
        cal_predictions = [evaluate_fit(model, values) for values in cal_basis[kind][WARMUP:]]
        errors = [[a - b for a, b in zip(forecast, target, strict=True)]
                  for forecast, target in zip(cal_predictions, calibration_y[WARMUP:], strict=True)]
        model["demi_largeurs"] = [width(series) for series in zip(*errors, strict=True)]
        models[kind] = model
    models["domaine"] = [(min(axis), max(axis)) for axis in zip(*fit_x[WARMUP:], strict=True)]
    return models


def predict(models, observations):
    if len(observations) <= WARMUP + 1:
        raise ValueError("Bloc d'observations trop court")
    records = []
    for i, (values, states) in enumerate(zip(observations, dynamic(observations), strict=True)):
        if i >= WARMUP:
            records.append({"i": i, "instantane": evaluate_fit(models["instantane"], values),
                            "dynamique": evaluate_fit(models["dynamique"], states),
                            "extrapole": any(not low <= value <= high for value, (low, high)
                                             in zip(values, models["domaine"], strict=True))})
    return records


def score(models, target_rows, predictions):
    if [row["i"] for row in predictions] != list(range(WARMUP, len(target_rows))):
        raise ValueError("Grilles des cibles et prédictions incompatibles")
    series = {}
    for j, name in enumerate(HIDDEN):
        target = [targets[j] for targets in target_rows[WARMUP:]]
        estimated = [row["dynamique"][j] for row in predictions]
        static = [row["instantane"][j] for row in predictions]
        prior = [estimated[0], *estimated[:-1]]
        covered_domain = [i for i, row in enumerate(predictions) if not row["extrapole"]]
        all_dates = range(len(target))
        common = range(1, len(target))
        widths = {key: models[key]["demi_largeurs"][j] for key in ("instantane", "dynamique")}
        aggregate = score_series(all_dates, target, estimated, widths["dynamique"])
        shared = {"dynamique": score_series(common, target, estimated, widths["dynamique"]),
                  "instantane": score_series(common, target, static, widths["instantane"]) }
        shared["persistance_mae"] = math.fsum(abs(prior[i] - target[i]) for i in common) / len(common)
        criteria = {
            "cible_variable": min(target) < max(target),
            "au_moins_95_pct_communes": len(common) * 100 >= 95 * len(target),
            "mae_inferieure_aux_deux_references": shared["dynamique"]["mae"] < min(
                shared["instantane"]["mae"], shared["persistance_mae"]),
            "couverture_au_moins_90_pct": aggregate["couvertes"] * 10 >= 9 * aggregate["n"],
        }
        series[name] = {"plage_mesuree": [min(target), max(target)], "ensemble": aggregate, "communes": shared,
                        "dans_domaine": score_series(covered_domain, target, estimated, widths["dynamique"]),
                        "hors_domaine": score_series([i for i in all_dates if predictions[i]["extrapole"]],
                                                    target, estimated, widths["dynamique"]),
                        "criteres": criteria, "satisfait": all(criteria.values())}
    return series


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("ajuster", "preparer", "predire", "noter"))
    parser.add_argument("--modele-sha256")
    parser.add_argument("--predictions-sha256")
    args = parser.parse_args()
    try:
        if args.phase == "ajuster":
            rows, summary = read_process("developpement.csv")
            write("modele.json", {"developpement": summary, "identite": identity(), "modeles": calibrate(rows)})
            return 0
        model = json.loads(verify("modele.json", args.modele_sha256))
        if model["identite"] != identity():
            raise ValueError("Le lecteur ou le protocole diffère du modèle scellé")
        if args.phase == "preparer":
            rows, summary = read_process("reserve.csv")
            if summary["debut"][:10] == model["developpement"]["debut"][:10]:
                raise ValueError("Jour réservé identique au jour de développement")
            if len(rows) <= WARMUP + 1:
                raise ValueError("Jour réservé trop court")
            observations, targets = split(rows)
            write("observations.json", observations)
            write("cibles.json", targets)
            write("manifeste.json", {"reserve": summary, "sha256_modele": args.modele_sha256,
                                    "sha256_observations": sha(Path("observations.json").read_bytes()),
                                    "sha256_cibles": sha(Path("cibles.json").read_bytes())})
            return 0
        manifest = json.loads(Path("manifeste.json").read_bytes())
        if manifest["sha256_modele"] != args.modele_sha256:
            raise ValueError("Le manifeste désigne un autre modèle")
        observations = json.loads(verify("observations.json", manifest["sha256_observations"]))
        computed = predict(model["modeles"], observations)
        if args.phase == "predire":
            write("predictions.json", computed)
            return 0
        if json.loads(verify("predictions.json", args.predictions_sha256)) != computed:
            raise ValueError("Prédictions incompatibles avant ouverture des cibles")
        targets = json.loads(verify("cibles.json", manifest["sha256_cibles"]))
        result = score(model["modeles"], targets, computed)
        write("resultats.json", {"manifeste": manifest, "developpement": model["developpement"],
                                 "sha256_predictions": args.predictions_sha256, "cibles": result})
        return 0 if all(value["satisfait"] for value in result.values()) else 1
    except (OSError, ValueError, KeyError, TypeError, ArithmeticError, csv.Error, IndexError, StopIteration) as error:
        print(f"Refus : {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
