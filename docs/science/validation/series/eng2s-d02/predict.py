"""Fit and seal predictions using only the projected observations."""

import argparse
import json
from math import ceil, fsum, isfinite
from pathlib import Path
from statistics import mean, pstdev

from prepare import DEV, FIT, N, SOURCE_HASH, digest, write


def quantile(values, probability, extra=0):
    ordered = sorted(values)
    rank = min(len(ordered), ceil(probability * (len(ordered) + extra)))
    return ordered[rank - 1]


def solve(matrix, vector):
    rows = [list(row) + [value] for row, value in zip(matrix, vector, strict=True)]
    for i in range(len(rows)):
        pivot = max(range(i, len(rows)), key=lambda j: abs(rows[j][i]))
        rows[i], rows[pivot] = rows[pivot], rows[i]
        divisor = rows[i][i]
        rows[i] = [cell / divisor for cell in rows[i]]
        for j in range(len(rows)):
            if i != j:
                weight = rows[j][i]
                rows[j] = [cell - weight * ref for cell, ref in zip(rows[j], rows[i], strict=True)]
    return [row[-1] for row in rows]


def inputs(current, previous, dynamic):
    if not dynamic:
        return current[:3]
    return current[:3] + [now - earlier for now, earlier in zip(current[:3], previous[:3], strict=True)]


def transform(values, centers, scales):
    return [(v - c) / s for v, c, s in zip(values, centers, scales, strict=True)]


def fit_model(features, targets):
    unscaled = list(zip(*features, strict=True))
    centers = [mean(values) for values in unscaled]
    scales = [pstdev(values) or 1.0 for values in unscaled]
    basis = [transform(values, centers, scales) for values in features]
    columns = list(zip(*basis, strict=True))
    intercept = mean(targets)
    covariance = [fsum(x * (y - intercept) for x, y in zip(column, targets, strict=True)) for column in columns]
    gram = [[fsum(a * b for a, b in zip(left, right, strict=True)) for right in columns] for left in columns]
    for i in range(len(gram)):
        gram[i][i] += len(features) * 0.001
    coefficients = solve(gram, covariance)

    return {
        "centers": centers,
        "scales": scales,
        "intercept": intercept,
        "coefficients": coefficients,
        "minima": [min(values) for values in unscaled],
        "maxima": [max(values) for values in unscaled],
    }


def estimate(values, model):
    basis = transform(values, model["centers"], model["scales"])
    prediction = model["intercept"] + fsum(v * c for v, c in zip(basis, model["coefficients"], strict=True))
    outside = any(not low <= v <= high for v, low, high in zip(values, model["minima"], model["maxima"], strict=True))
    return prediction, outside


def chronicle(fixture):
    if (
        set(fixture) != {"development_rows", "fit_rows", "rows", "source_sha256"}
        or fixture["development_rows"] != DEV
        or fixture["fit_rows"] != FIT
        or fixture["source_sha256"] != SOURCE_HASH
    ):
        raise ValueError("Manifeste des observations inattendu")
    rows = fixture["rows"]
    if len(rows) != N or any(
        len(row) != (4 if i < DEV else 3) or not all(isfinite(value) for value in row)
        for i, row in enumerate(rows)
    ):
        raise ValueError("Une observation est invalide ou contient la cible réservée")
    truth_dev = [row[3] for row in rows[:DEV]]
    result = {
        "first_rank": DEV + 1,
        "peak_abs_flow": quantile([abs(v) for v in truth_dev], 0.9),
        "persistence": truth_dev[-1],
        "models": {},
    }
    for name, dynamic in [("static", False), ("dynamic", True)]:
        features = [inputs(current, previous, dynamic) for previous, current in zip(rows, rows[1:])]
        model = fit_model(features[:FIT - 1], truth_dev[1:FIT])
        predictions = [estimate(values, model) for values in features]
        half_width = quantile([
            abs(value - expected)
            for (value, _), expected in zip(predictions[FIT - 1:DEV - 1], truth_dev[FIT:DEV], strict=True)
        ], 0.9, extra=1)
        result["models"][name] = {
            "fit": model,
            "half_width": half_width,
            "predictions": predictions[DEV - 1:],
        }
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    observations = args.folder / "observations.json"
    predictions = args.folder / "predictions.json"
    write(predictions, chronicle(json.loads(observations.read_text())))
    write(args.folder / "predictions.sha256.json", {path.name: digest(path) for path in (observations, predictions)})


if __name__ == "__main__":
    main()
