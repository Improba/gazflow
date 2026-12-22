"""Comparer trois conductances exploratoires aux 96 lectures de Dutton et Coverdill."""
import argparse
from bisect import bisect_left
from functools import lru_cache, partial
import json
from math import isclose, isfinite, pi, sqrt
from operator import ge, le
from pathlib import Path
from statistics import fmean
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from compare import readings, require

MODELS = ("adiabatic", "isothermal")
FINITE = "finite_exchange"
CASES = (
    ("fast", 0.00492, 0.00636, 0.085),
    ("slow", 0.0291, 0.00163, 0.093),
)
COEFFICIENTS = (1, 10, 100)
RECTANGLES = {"compatible": (0.15, 0.0075), "expanded": (0.162, 0.0115)}
HORIZONS = (6.0, 5.25)
TOL = 1e-8


def load(name):
    return json.loads((HERE.parent / name).read_text())


def run(binary, request):
    result = subprocess.run(
        [binary, "vessel", "-"],
        input=json.dumps(request),
        text=True,
        capture_output=True,
    )
    if result.returncode:
        raise ValueError(f"CLI ({result.returncode}): {result.stderr.strip()}\n{request}")
    data = json.loads(result.stdout)
    require(data["method"] == "isolated_vessel_comparison/v1", "Méthode CLI")
    expected = (*MODELS, FINITE) if "wall_conductance_w_k" in request else MODELS
    require(all(data.get(model) is not None for model in expected), "Série absente")
    if FINITE not in expected:
        require(data.get(FINITE) is None, "Série finie sans conductance")
    return data


def pressure_grid(data, request, model, scale):
    series = data[model]
    rows = series["samples"]
    require(len(rows) == 121, (model, "Taille de la grille"))
    if model == FINITE:
        require(series["equalization_s"] is None, "Égalisation asymptotique attendue")

    p0 = request["pressure_pa_abs"]
    t0 = request["temperature_k"]
    pb = request["back_pressure_pa_abs"] / p0
    mass0 = p0 * request["volume_m3"] / (request["gas_constant_j_kg_k"] * t0)
    heat_scale = p0 * request["volume_m3"]
    require(isclose(data["initial_mass_kg"], mass0, rel_tol=TOL), "Masse initiale")
    times, pressures = [], []
    previous_p, previous_mass, previous_heat = 1.0, 0.0, 0.0
    for index, row in enumerate(rows):
        elapsed = row["time_s"]
        p = row["pressure_pa_abs"] / p0
        temperature = row["temperature_k"] / t0
        flow = row["mass_flow_kg_s"] * scale / mass0
        mass = row["discharged_mass_kg"] / mass0
        heat = row["wall_heat_j"] / heat_scale
        require(all(map(isfinite, (elapsed, p, temperature, flow, mass, heat))),
                (model, index, "Valeur non finie"))
        require(isclose(elapsed, request["duration_s"] * index / 120, rel_tol=1e-12),
                (model, index, "Date de sortie"))
        require(pb - TOL <= p <= previous_p + TOL and p <= 1 + TOL,
                (model, index, "Pression", p, previous_p))
        require(0 < temperature <= 1 + TOL and flow >= -TOL,
                (model, index, "Température ou débit"))
        require(abs(p / temperature + mass - 1) <= TOL and mass >= previous_mass - TOL,
                (model, index, "Bilan de masse"))
        require(heat >= previous_heat - TOL, (model, index, "Chaleur cumulée"))
        if model == "adiabatic":
            require(abs(heat) <= TOL, "Chaleur adiabatique")
        if model == "isothermal":
            require(abs(heat - (1 - p)) <= TOL and abs(temperature - 1) <= TOL,
                    "Chaleur ou température isotherme")
        previous_p, previous_mass, previous_heat = p, mass, heat
        times.append(elapsed / scale)
        pressures.append(p)
    return times, pressures


def bracket(grid, tau):
    times, pressure = grid
    index = bisect_left(times, tau)
    if times[index] == tau:
        return pressure[index], pressure[index], pressure[index]
    lo, hi = pressure[index], pressure[index - 1]
    weight = (tau - times[index - 1]) / (times[index] - times[index - 1])
    return lo, hi, hi + weight * (lo - hi)


def compare_at(grid, exact, tau, threshold, comparator):
    lower, upper, _ = bracket(grid, tau)
    first = comparator(lower - TOL, threshold)
    last = comparator(upper + TOL, threshold)
    if first == last:
        return first
    return comparator(exact(tau), threshold)


def metrics(points, grids, exact):
    primary, secondary = grids
    predictions = [bracket(primary, tau)[2] for tau, _ in points]
    residuals = [p - measured for p, (_, measured) in zip(predictions, points, strict=True)]
    dates = {tau for tau, _ in points}
    intersections = {}
    for key, (dt, dp) in RECTANGLES.items():
        count = 0
        for tau, p in points:
            left, right = max(0.0, tau - dt), tau + dt
            dates.update((left, right))
            count += (
                compare_at(primary, exact, right, p + dp, le)
                and compare_at(primary, exact, left, p - dp, ge)
            )
        intersections[key] = count
    exact_checks = []
    for index in (0, 24, 47):
        tau = points[index][0]
        p = exact(tau)
        exact_checks.append({
            "tau": tau,
            "pressure": p,
            "primary_error": bracket(primary, tau)[2] - p,
            "secondary_error": bracket(secondary, tau)[2] - p,
        })
    return {
        "count": len(points),
        "bias": fmean(residuals),
        "mae": fmean(map(abs, residuals)),
        "max_abs": max(map(abs, residuals)),
        **intersections,
        "max_grid_change": max(abs(bracket(primary, t)[2] - bracket(secondary, t)[2])
                               for t in dates),
        "exact_checks": exact_checks,
        "pressures": predictions,
    }


def analyze(binary, request, scale, points, models):
    p0 = request["pressure_pa_abs"]

    @lru_cache(maxsize=None)
    def sample(tau):
        return run(binary, dict(request, duration_s=tau * scale))

    primary, secondary = [sample(tau) for tau in HORIZONS]

    def exact(model, tau):
        if tau == 0:
            return 1.0
        last = sample(tau)[model]["samples"][-1]
        require(isclose(last["time_s"], tau * scale, rel_tol=1e-12),
                (model, tau, "Date terminale"))
        pressure = last["pressure_pa_abs"] / p0
        require(isfinite(pressure), (model, tau, "Pression terminale"))
        return pressure

    scores = {}
    for model in models:
        grids = [
            pressure_grid(data, dict(request, duration_s=tau * scale), model, scale)
            for data, tau in zip((primary, secondary), HORIZONS, strict=True)
        ]
        scores[model] = metrics(points, grids, partial(exact, model))
    return primary, scores


def experiment(binary, setup, markers, air, reference):
    key, volume, diameter, back = setup
    points = readings(markers)
    p0 = air["pressure_pa_abs"]
    area = pi * (diameter / 2)**2
    request = dict(air, volume_m3=volume, area_m2=area, back_pressure_pa_abs=p0 * back,
                   target_pa_abs=.15 * p0)
    sound = sqrt(air["gamma"] * air["gas_constant_j_kg_k"] * air["temperature_k"])
    scale = volume / (area * sound)
    wall_area = (36 * pi * volume**2)**(1 / 3)
    capacity = p0 * volume / ((air["gamma"] - 1) * air["temperature_k"])

    witnesses, limits = analyze(binary, request, scale, points, MODELS)
    for model, result in limits.items():
        before = reference[model]
        difference = max(abs(p - q) for p, q in
                         zip(result["pressures"], before["pressures"], strict=True))
        require(difference <= 1e-3, (key, model, "Écart au témoin archivé", difference))
        for count in RECTANGLES:
            require(result[count] == before[count],
                    (key, model, count, result[count], before[count]))
        result["max_archived_pressure_delta"] = difference

    alternative = {}
    for h in COEFFICIENTS:
        ua = h * wall_area
        data, outcome = analyze(
            binary, dict(request, wall_conductance_w_k=ua), scale, points, (FINITE,)
        )
        require(all(data[model] == witnesses[model] for model in MODELS),
                (key, h, "Modification des témoins avec conductance"))
        alternative[str(h)] = {
            "wall_conductance_w_k": ua,
            "dimensionless_conductance": ua * scale / capacity,
            **outcome[FINITE],
        }

    return {
        "characteristic_time_s": scale,
        "equivalent_sphere_area_m2": wall_area,
        "initial_gas_heat_capacity_j_k": capacity,
        **limits,
        FINITE: alternative,
    }


def verify_archive(actual, archived, path="mesures"):
    if isinstance(archived, dict):
        require(isinstance(actual, dict) and actual.keys() == archived.keys(),
                (path, "Clés différentes de l'archive"))
        for key in archived:
            verify_archive(actual[key], archived[key], f"{path}.{key}")
    elif isinstance(archived, list):
        require(isinstance(actual, list) and len(actual) == len(archived),
                (path, "Longueur différente de l'archive"))
        for index, (value, reference) in enumerate(zip(actual, archived, strict=True)):
            verify_archive(value, reference, f"{path}[{index}]")
    elif isinstance(archived, float):
        require(isclose(actual, archived, rel_tol=0.0, abs_tol=1e-6),
                (path, actual, archived))
    else:
        require(actual == archived, (path, actual, archived))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--check", action="store_true", help="comparer à mesures.json")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    raw = load("points.json")
    air = load("etude/air.json")
    archived = load("comparaison.json")
    report = {
        case[0]: experiment(binary, case, raw[case[0]], air, archived[case[0]])
        for case in CASES
    }
    if args.check:
        archived_report = json.loads((HERE / "mesures.json").read_text())
        verify_archive(report, archived_report)
        print("Rejeu conforme à mesures.json.")
    else:
        print(json.dumps(report, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
