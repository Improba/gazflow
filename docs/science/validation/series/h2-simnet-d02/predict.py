"""Prepare two masked predictions from permitted D01 inputs using the Python standard library."""

import argparse
import csv
import json
import math
from pathlib import Path
from statistics import median, mean, pstdev

TARGETS = ("PS2", "MFS4")
CHANNELS = tuple(f"PS{i}" for i in range(1, 13)) + tuple(f"MFS{i}" for i in range(1, 5))
FEATURES = tuple(sensor for sensor in CHANNELS if sensor not in TARGETS)
CALIBRATION_END = 4000
FIT_END = 2800
EVAL_START, EVAL_END = 5000, 20_000


def load(path, channels, start, end):
    with path.open() as source:
        data = json.load(source)
    sensors = {sensor["id"]: sensor for sensor in data["sensors"]}
    if (data["schema_version"] != "gazflow-measurements/v1"
            or data["window_start_utc_ms"] != 1000 * start
            or data["window_end_utc_ms"] != 1000 * end
            or set(sensors) != set(channels)
            or len(sensors) != len(data["sensors"])):
        raise ValueError(f"Unexpected archive metadata in {path.name}")
    for sensor, metadata in sensors.items():
        expected = "pa_abs" if sensor.startswith("PS") else "kg_s"
        if metadata["unit"] != expected:
            raise ValueError(f"{sensor} has incompatible unit")
    values = {sensor: [None] * (end - start) for sensor in channels}
    noise = {}
    for event in data["events"]:
        at, sensor = event["measured_utc_ms"], event["sensor"]
        value, sigma = event["value"], event["uncertainty_stddev"]
        row = at // 1000 - start
        if (sensor not in values or at % 1000 or not 0 <= row < end - start
                or event["received_utc_ms"] != at or event["revision"] != 1
                or event["quality"] != "good" or event.get("window_start_utc_ms") is not None
                or values[sensor][row] is not None or not math.isfinite(value)
                or (sensor.startswith("PS") and value <= 0.0)
                or not math.isfinite(sigma) or sigma <= 0 or sigma != noise.setdefault(sensor, sigma)):
            raise ValueError(f"Unexpected input at {at} for {sensor}")
        values[sensor][row] = value
    if any(None in series for series in values.values()):
        raise ValueError("Missing input sample")
    return values, noise


def design(values, means, deviations):
    return [(1.0, *( (value - center) / scale
                    for value, center, scale in zip(row, means, deviations, strict=True)))
            for row in zip(*(values[name] for name in FEATURES), strict=True)]


def solve(rows, targets, weights):
    """Cholesky solution of the well-scaled penalized least-squares system."""
    size = len(rows[0])
    matrix = [[0.0] * size for _ in range(size)]
    rhs = [0.0] * size
    for row, y, weight in zip(rows, targets, weights, strict=True):
        for i, xi in enumerate(row):
            weighted = weight * xi
            rhs[i] += weighted * y
            for j in range(i + 1):
                matrix[i][j] += weighted * row[j]
    for i in range(1, size):
        matrix[i][i] += len(rows) * 1e-4
    lower = [[0.0] * size for _ in range(size)]
    for i in range(size):
        for j in range(i + 1):
            value = matrix[i][j] - math.fsum(lower[i][k] * lower[j][k] for k in range(j))
            lower[i][j] = math.sqrt(value) if i == j else value / lower[j][j]
    forward = [0.0] * size
    for i in range(size):
        forward[i] = (rhs[i] - math.fsum(lower[i][j] * forward[j] for j in range(i))) / lower[i][i]
    beta = [0.0] * size
    for i in reversed(range(size)):
        beta[i] = (forward[i] - math.fsum(lower[j][i] * beta[j] for j in range(i + 1, size))) / lower[i][i]
    return beta


def evaluate(row, beta):
    return math.fsum(x * b for x, b in zip(row, beta, strict=True))


def fit(rows, y, sigma):
    offset = mean(y)
    centered = [value - offset for value in y]
    beta = solve(rows, centered, [1.0] * len(y))
    for _ in range(8):
        residuals = [value - evaluate(row, beta) for value, row in zip(centered, rows, strict=True)]
        center = median(residuals)
        mad = median(abs(residual - center) for residual in residuals)
        limit = max(sigma, 1.345 * 1.4826 * mad)
        weights = [limit / max(limit, abs(residual)) for residual in residuals]
        beta = solve(rows, centered, weights)
    beta[0] += offset
    return beta


def predict(calibration_path, observations_path, output):
    calibration, noise = load(calibration_path, CHANNELS, 0, CALIBRATION_END)
    observations, _ = load(observations_path, FEATURES, EVAL_START, EVAL_END)
    means = [mean(calibration[sensor][:FIT_END]) for sensor in FEATURES]
    deviations = [pstdev(calibration[sensor][:FIT_END]) or noise[sensor] for sensor in FEATURES]
    bounds = [(min(calibration[sensor][:FIT_END]) - 3 * noise[sensor],
               max(calibration[sensor][:FIT_END]) + 3 * noise[sensor]) for sensor in FEATURES]
    calibration_rows = design(calibration, means, deviations)
    evaluation_rows = design(observations, means, deviations)
    statuses = ["extrapolation" if any(value < low or value > high
                                      for value, (low, high) in zip(row, bounds, strict=True)) else "in_range"
                for row in zip(*(observations[sensor] for sensor in FEATURES), strict=True)]
    output.mkdir()
    model = {"features": FEATURES, "feature_center": means, "feature_scale": deviations,
             "feature_bounds": bounds, "targets": {}}
    for sensor in TARGETS:
        beta = fit(calibration_rows[:FIT_END], calibration[sensor][:FIT_END], noise[sensor])
        residuals = sorted(abs(evaluate(row, beta) - value) for row, value in
                           zip(calibration_rows[FIT_END:], calibration[sensor][FIT_END:], strict=True))
        half_width = residuals[math.ceil(0.95 * (len(residuals) + 1)) - 1]
        persistence = calibration[sensor][-1]
        model["targets"][sensor] = {"coefficients": beta, "half_width": half_width,
                                    "persistence": persistence}
        with (output / f"{sensor}.csv").open("x", newline="") as handle:
            writer = csv.writer(handle, lineterminator="\n")
            writer.writerow(("utc_ms", "estimate", "lower", "upper", "persistence", "status"))
            for index, (row, status) in enumerate(zip(evaluation_rows, statuses, strict=True), EVAL_START):
                estimate = evaluate(row, beta)
                writer.writerow((1000 * index, estimate, estimate - half_width, estimate + half_width,
                                 persistence, status))
    with (output / "model.json").open("x") as handle:
        json.dump(model, handle, indent=2, allow_nan=False, sort_keys=True)
        handle.write("\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("calibration", "observations", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    predict(args.calibration, args.observations, args.output)
