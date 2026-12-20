#!/usr/bin/env python3
"""Estimation de deux voies réservées de MetroPT2, sans dépendance externe."""

import argparse
import csv
import hashlib
import json
import math
import sys
from datetime import datetime
from pathlib import Path
from statistics import median

SIZE = 524288
FIT = (0, 12096634, 24193268)
CAL = (60483172, 120966344)
TEST = (302415860, 604831721, 907247582)
INPUTS = ("TP2", "Oil_temperature", "Motor_current")
TARGETS = ("TP3", "Flowmeter")
HEADER = (
    "timestamp,TP2,TP3,H1,DV_pressure,Reservoirs,Oil_temperature,Flowmeter,Motor_current,"
    "COMP,DV_eletric,Towers,MPG,LPS,Pressure_switch,Oil_level,Caudal_impulses,"
    "gpsLat,gpsLong,gpsSpeed,gpsQuality"
).split(",")


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def verify(path, expected):
    raw = Path(path).read_bytes()
    if sha(raw) != expected:
        raise ValueError(f"Empreinte refusée pour {path}")
    return raw


def data(path):
    return json.loads(Path(path).read_bytes())


def identity():
    return {
        "sha256_protocole": sha(Path(__file__).with_name("protocole.md").read_bytes()),
        "sha256_lecteur": sha(Path(__file__).read_bytes()),
    }


def write(path, value):
    with Path(path).open("x", encoding="utf-8") as file:
        json.dump(value, file, ensure_ascii=False, indent=2, allow_nan=False, sort_keys=True)
        file.write("\n")


def number(value):
    parsed = float(value)
    if not math.isfinite(parsed):
        raise ValueError("Capteur non fini")
    return parsed


def timestamp(value):
    parsed = datetime.fromisoformat(value)
    if parsed.utcoffset() is not None:
        raise ValueError("Fuseau inattendu")
    return parsed


def read_slice(raw, start):
    if len(raw) != SIZE:
        raise ValueError(f"Taille de plage incohérente à {start}")
    lines = raw.split(b"\n")
    if start == 0 and lines[0].decode("ascii").rstrip("\r").split(",") != HEADER:
        raise ValueError("En-tête MetroPT2 incompatible")
    # À une borne non alignée, la première ligne peut être incomplète.
    columns = [HEADER.index(channel) for channel in INPUTS + TARGETS]
    reader = csv.reader(line.decode("ascii") for line in lines[1:-1])
    observations = []
    previous = None
    gaps = 0
    for fields in reader:
        if len(fields) != len(HEADER):
            raise ValueError(f"Largeur de ligne inattendue à {start}")
        date = timestamp(fields[0])
        if previous is not None:
            elapsed = (date - previous).total_seconds()
            if elapsed <= 0:
                raise ValueError(f"Horloge non strictement croissante à {fields[0]}")
            gaps += elapsed > 2
        values = [number(fields[index]) for index in columns]
        observations.append((fields[0], values[:len(INPUTS)], values[len(INPUTS):]))
        previous = date
    if not observations:
        raise ValueError(f"Aucune ligne complète à {start}")
    return observations, {
        "sha256": sha(raw),
        "lignes": len(observations),
        "premiere": observations[0][0],
        "derniere": observations[-1][0],
        "intervalles_superieurs_a_2_s": gaps,
    }


def read_blocks(starts, after=None):
    groups = {}
    inventory = {}
    for start in starts:
        rows, summary = read_slice(Path(f"plage-{start}.csv").read_bytes(), start)
        first = timestamp(summary["premiere"])
        if after is not None and first <= after:
            raise ValueError(f"Chevauchement chronologique à {start}")
        groups[str(start)] = rows
        inventory[str(start)] = summary
        after = timestamp(summary["derniere"])
    return groups, inventory, after


def features(values, centers, scales):
    a, b, c = ((value - center) / scale for value, center, scale in zip(values, centers, scales, strict=True))
    return (1, a, b, c, a * a, b * b, c * c, a * b, a * c, b * c)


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


def interval(errors):
    ordered = sorted(map(abs, errors))
    if len(ordered) < 30:
        raise ValueError("Moins de 30 résidus de calibration")
    rank = (9 * (len(ordered) + 1) + 9) // 10
    return ordered[rank - 1]


def estimate(values, model):
    basis = features(values, model["centres"], model["echelles"])
    return [math.fsum(a * b for a, b in zip(coefficients, basis, strict=True))
            for coefficients in model["coefficients"]]


def fit(rows, calibration):
    count = len(rows)
    if count < 30:
        raise ValueError("Moins de 30 lignes d'ajustement")
    sensors = list(zip(*(values for _, values, _ in rows), strict=True))
    centers = [math.fsum(sensor) / count for sensor in sensors]
    scales = [math.sqrt(math.fsum((value - center) ** 2 for value in sensor) / count)
              for sensor, center in zip(sensors, centers, strict=True)]
    if any(scale == 0 for scale in scales):
        raise ValueError("Entrée constante sur l'ajustement")
    design = list(zip(*(features(values, centers, scales) for _, values, _ in rows), strict=True))
    labels = list(zip(*(targets for _, _, targets in rows), strict=True))
    gram = [[math.fsum(a * b for a, b in zip(first, second, strict=True))
             + (0.001 * count if i == j and i else 0)
             for j, second in enumerate(design)] for i, first in enumerate(design)]
    model = {
        "centres": centers,
        "echelles": scales,
        "coefficients": [solve(gram, [math.fsum(a * b for a, b in zip(feature, label, strict=True))
                                      for feature in design]) for label in labels],
        "references_fixes": [median(label) for label in labels],
    }
    errors = []
    for _, values, truth in calibration:
        errors.append([predicted - actual for predicted, actual in zip(estimate(values, model), truth, strict=True)])
    model["demi_largeurs"] = [interval(target_errors) for target_errors in zip(*errors, strict=True)]
    return model


def mask(groups):
    observations = {key: [[date, values] for date, values, _ in rows] for key, rows in groups.items()}
    targets = {key: [[date, values] for date, _, values in rows] for key, rows in groups.items()}
    return observations, targets


def predict(observations, model):
    predictions = {}
    for group, rows in observations.items():
        previous = None
        result = []
        for date, values in rows:
            current_time = timestamp(date)
            if previous is not None and current_time <= previous[0]:
                raise ValueError("Observations hors ordre")
            persistence = None
            if previous is not None and (current_time - previous[0]).total_seconds() <= 2:
                persistence = previous[1]
            current = estimate(values, model)
            result.append([date, current, persistence])
            previous = (current_time, current)
        predictions[group] = result
    return predictions


def evaluate(predictions, targets, model):
    blocks = {}
    for group, rows in targets.items():
        paired = []
        for (date, observed), (prediction_date, current, persistence) in zip(rows, predictions[group], strict=True):
            if date != prediction_date:
                raise ValueError("Horloges des cibles et prédictions incompatibles")
            paired.append((observed, current, persistence))
        blocks[group] = paired
    if targets.keys() != predictions.keys():
        raise ValueError("Blocs des cibles et prédictions incompatibles")

    report = {}
    for index, name in enumerate(TARGETS):
        width = model["demi_largeurs"][index]
        constant = model["references_fixes"][index]
        stats = {group: metrics(rows, index, width, constant) for group, rows in blocks.items()}
        aggregate = metrics(flatten(blocks), index, width, constant)
        overall_error = aggregate["mae_estimation_commune"]
        criteria = {
            "au_moins_95_pct_communes": aggregate["dates_communes"] * 100 >= aggregate["dates"] * 95,
            "mae_inférieure_aux_deux_references": overall_error is not None and (
                overall_error < min(aggregate["mae_reference_fixe_commune"], aggregate["mae_persistance_commune"])
            ),
            "couverture_au_moins_90_pct": aggregate["couvertes"] * 10 >= aggregate["dates"] * 9,
        }
        report[name] = {"ensemble": aggregate, "blocs": stats, "criteres": criteria,
                        "satisfait": all(criteria.values())}
    return report


def metrics(rows, index, width, constant):
    signed = [estimate[index] - target[index] for target, estimate, _ in rows]
    errors = sorted(map(abs, signed))
    count = len(errors)
    common = [(target[index], estimate[index], prior[index])
              for target, estimate, prior in rows if prior is not None]
    n = len(common)
    covered = sum(error <= width for error in errors)
    return {
        "dates": count,
        "dates_communes": n,
        "mae_estimation": math.fsum(errors) / count,
        "mae_estimation_commune": math.fsum(abs(est - target) for target, est, _ in common) / n if n else None,
        "mae_persistance_commune": math.fsum(abs(prior - target) for target, _, prior in common) / n if n else None,
        "mae_reference_fixe_commune": math.fsum(abs(constant - target) for target, _, _ in common) / n if n else None,
        "biais": math.fsum(signed) / count,
        "erreur_absolue_p95": errors[(95 * count + 99) // 100 - 1],
        "demi_largeur": width,
        "couvertes": covered,
        "couverture": covered / count,
    }


def flatten(groups):
    return [row for rows in groups.values() for row in rows]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("ajuster", "preparer", "predire", "noter"))
    parser.add_argument("--modele-sha256")
    parser.add_argument("--predictions-sha256")
    args = parser.parse_args()
    try:
        if args.phase == "ajuster":
            fit_rows, inventory, end_fit = read_blocks(FIT)
            calibration, inventory_cal, end_cal = read_blocks(CAL, end_fit)
            model = fit(flatten(fit_rows), flatten(calibration))
            write("modele.json", model | identity() | {"plages": inventory | inventory_cal,
                                                       "fin_calibration": end_cal.isoformat()})
            return 0

        raw = verify("modele.json", args.modele_sha256)
        model = json.loads(raw)
        if any(model[key] != value for key, value in identity().items()):
            raise ValueError("Le lecteur ou le protocole diffère du modèle scellé")
        if args.phase == "preparer":
            groups, inventory, _ = read_blocks(TEST, timestamp(model["fin_calibration"]))
            observations, targets = mask(groups)
            write("observations.json", observations)
            write("cibles.json", targets)
            write("manifeste-test.json", {"plages": inventory, "sha256_modele": args.modele_sha256,
                                         "sha256_observations": sha(Path("observations.json").read_bytes()),
                                         "sha256_cibles": sha(Path("cibles.json").read_bytes())})
            return 0
        manifest = data("manifeste-test.json")
        if manifest["sha256_modele"] != args.modele_sha256:
            raise ValueError("Le manifeste de test désigne un autre modèle")
        observed = json.loads(verify("observations.json", manifest["sha256_observations"]))
        if args.phase == "predire":
            write("predictions.json", predict(observed, model))
            return 0

        predictions = json.loads(verify("predictions.json", args.predictions_sha256))
        if predictions != predict(observed, model):
            raise ValueError("Prédictions incohérentes avec les seules observations")
        targets = json.loads(verify("cibles.json", manifest["sha256_cibles"]))
        report = evaluate(predictions, targets, model)
        write("resultats.json", {"manifeste": manifest, "sha256_predictions": args.predictions_sha256,
                                 "sensors": report})
        return 0 if all(value["satisfait"] for value in report.values()) else 1
    except (OSError, KeyError, TypeError, ValueError, ArithmeticError, csv.Error) as error:
        print(f"Refus : {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
