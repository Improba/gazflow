"""Contrôle du réglage de Newton à commandes B14 inchangées."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from check_active_day import ACTIVE, finite, reasons
from maillage11 import FIELDS, MARGINS, NETWORK, PLANS, differences, require

TOLERANCES = {"service": (1e-10, 1e-12), "strict": (2e-13, 1e-14)}
COMMANDS = {"nominal": PLANS["nominal"], "peak": PLANS["peak"],
            "pressure": "e2569e0898ddd23ca8b54b7d32c24af75ec95a254716b2871e50a1d7246e08c7"}
KEYS = [(case, arm) for case in COMMANDS for arm in TOLERANCES]
CS1, CS2 = ACTIVE[11]


def schedule(case, time):
    """Valeurs horaires interpolées, sans lecture des commandes Rust."""
    h, seconds = divmod(time, 3600)

    def knot(hour):
        wave = math.sin(math.tau * hour / 24)
        crest = max(0., wave)
        factor = 1 + .01 * wave + (0 if case == "nominal" else .02 * crest)
        return factor, 5500 + (82.5 * crest if case == "peak" else 0)

    factor, rpm = (a + seconds / 3600 * (b - a) for a, b in zip(knot(h), knot(h + 1)))
    demand = {"exit01": 30.675 * factor, "exit02": 52.499 * factor, "exit03": 52.499 * factor}
    return demand, {CS1: 4100 / 60, CS2: rpm / 60}, 6e6 * (1 if case == "nominal" else factor)


def errors(case, point):
    demand, target, pressure = schedule(case, point["time_s"])
    speed = point["speed_per_s"]
    require(set(speed) == set(target) and all(len(v) == 1 for v in speed.values()), "Machines")
    observed = point["injection_kg_s"]
    require(all(finite(observed[k]) for k in demand)
            and all(finite(v[0]) for v in speed.values()), "Mesures non finies")
    return (max(abs(observed[k] + v) for k, v in demand.items()),
            max(abs(speed[k][0] - v) for k, v in target.items()),
            abs(point["pressure_pa"]["entry01"] - pressure))


def read(path):
    with path.open(encoding="utf-8") as log:
        rows = [json.loads(line.split("B14-PRECISION11 ", 1)[1]) for line in log if "B14-PRECISION11 " in line]
    require([(r["case"], r["arm"]) for r in rows] == KEYS, "Matrice absente ou incorrecte")
    return dict(zip(KEYS, rows))


def verify(row):
    case, arm = row["case"], row["arm"]
    require(row["size"] == 11 and row["step_s"] == 300 and row["plan_sha256"] == COMMANDS[case]
            and row["variant"] == ("nominal" if case == "nominal" else "peak"), "Calendrier")
    issues = reasons(row)
    if "error" in row:
        return dict(complete=False, issues=issues)
    stamp = row["stamp"]
    solver = stamp["solver_options"]
    model = stamp["model_options"]
    require(stamp["network_sha256"] == NETWORK and stamp["boundaries_sha256"] == COMMANDS[case]
            and stamp["eos_evaluation"] == "direct"
            and model == dict(eos="ideal_gas", friction="nikuradse", convective_term=False,
                              quality=False, thermal=False,
                              reference_conditions=dict(pressure_pa=101325, temperature_k=273.15))
            and (solver["relative_tolerance"], solver["continuity_tolerance"]) == TOLERANCES[arm]
            and solver["integrator"] == "tr_bdf2" and solver["max_iterations"] == 80
            and solver["step_control"]["adaptive"] is False
            and solver["step_control"]["max_seconds"] == 300, "Modèle ou réglage")
    points = row["series"]
    steps = row["balance"]["accepted_steps"]
    summary = dict(complete=False, steps=steps, issues=issues, trace_sha256=row["trace_sha256"],
                   signed_kg=row["residual_kg"], absolute_kg=row["balance"]["residual"]["absolute_kg"],
                   failures=row["failures"])
    if "error" in row["outcome"]:
        summary["last_s"] = row["balance"]["last_accepted_time_s"]
        return summary
    require(steps == 288 and len(points) == steps + 1 and row["outcome"]["rejected"] == 0
            and row["outcome"]["reductions"] == [], "Grille ou couverture")
    require(set(k for k in row["margins"] if k.endswith("_pa")) == MARGINS, "Marges")
    for i, point in enumerate(points):
        require(point["time_s"] == i * 300 and finite(point["stock_kg"]) and point["stock_kg"] > 0
                and finite(point["cumulative_kg"]), f"Instant {i}")
        for key, names in FIELDS.items():
            require(set(point[key]) == names and all(map(finite, point[key].values())), f"{i} {key}")
        require(set(point["modes"]["stations"]) == {CS1, CS2}, "Modes incomplets")
    require(points[0]["stock_kg"] == row["initial_kg"]
            and abs(points[-1]["stock_kg"] - row["final_kg"]) <= 1e-10 * row["initial_kg"]
            and points[-1]["cumulative_kg"] == row["residual_kg"], "Stock ou bilan")
    expected = {id_: ["compression", "setpoint"] for id_ in ACTIVE[11]}
    if any(p["modes"]["stations"] != expected for p in points):
        issues.append("Consigne de vitesse inactive")
    flow, speed, pressure = map(max, zip(*(errors(case, p) for p in points)))
    if flow > 1e-6 or speed > 1e-6 or pressure > 1:
        issues.append("Écart de soutirage, de vitesse ou de pression imposée")
    for key in ("exit02", "exit03"):
        v, t = row["margins"][key + "/min_pa"]
        lo, first = min((p["pressure_pa"][key], p["time_s"]) for p in points)
        require(t == first and abs(lo - 4e6 - v) <= 1e-6, "Marge de sortie")
    summary.update(complete=True, pressure_margin_pa=row["pressure_min_pa"],
                   exit_minima={k: row["margins"][k + "/min_pa"] for k in ("exit02", "exit03")},
                   max_abs_cumulative_kg=max(abs(p["cumulative_kg"]) for p in points),
                   max_demand_error_kg_s=flow, max_speed_error_per_s=speed,
                   max_anchor_error_pa=pressure)
    return summary


def report(first, second):
    require(not first.samefile(second), "Deux journaux requis")
    rows = read(first)
    require(rows == read(second), "Rejeu différent")
    cases = {}
    historical = json.loads((HERE.parent / "maillage11.json").read_text())["studies"]
    for case in COMMANDS:
        left, right = (rows[case, arm] for arm in TOLERANCES)
        result = {arm: verify(rows[case, arm]) for arm in TOLERANCES}
        expected = ("e9028aff1d093068b0de16fef91806f9a820dfb06618a780c69e1711e0da6917"
                    if case == "pressure" else historical[case]["cases"][0]["trace_sha256"])
        result["historical_trace_match"] = left.get("trace_sha256") == expected
        if all(result[arm]["complete"] for arm in TOLERANCES):
            tol = dict(relative_tolerance=2e-13, continuity_tolerance=1e-14)
            require(dict(left["stamp"]["solver_options"], **tol) == right["stamp"]["solver_options"],
                    "Changement non prévu du solveur")
            result["mode_differences"] = sum(a["modes"] != b["modes"]
                                             for a, b in zip(left["series"], right["series"]))
            result["differences"] = differences(left, right, 300)
        cases[case] = result
    return dict(protocol_sha256=hashlib.sha256((HERE / "protocole.md").read_bytes()).hexdigest(),
                network_sha256=NETWORK, commands=COMMANDS, tolerances=TOLERANCES, cases=cases)


def matches_protocol(result):
    """Le témoin à pression seule doit échouer sur ses deux sorties et seulement là."""
    for case in COMMANDS:
        pair = result["cases"][case]
        if not pair["historical_trace_match"] or pair.get("mode_differences") != 0:
            return False
        for arm in TOLERANCES:
            row = pair[arm]
            if not row["complete"]:
                return False
            if case != "pressure":
                if row["issues"]:
                    return False
                continue
            keys = {"exit02/min_pa", "exit03/min_pa"}
            if (set(row["failures"]) != keys or len(row["issues"]) != 5
                    or any(row["exit_minima"][node][0] >= -1 for node in ("exit02", "exit03"))):
                return False
    return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs=2, type=Path)
    result = report(*parser.parse_args().logs)
    print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    sys.exit(int(not matches_protocol(result)))
