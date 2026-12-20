"""Contrôle du témoin synthétique GasLib-582. Python 3.10+, bibliothèque standard."""
import argparse
import json
import math
import statistics
import sys
from pathlib import Path

from xml_limits import check_ports, read_network

PROTOCOL = json.loads(Path(__file__).with_name("protocol.json").read_text())
TOL = PROTOCOL["tolerance"]
SENSORS = ["sink_9", "sink_113", "sink_116", "sink_122"]
STATIONS = [f"compressorStation_{i}" for i in range(1, 6)]
LEVELS = [0, 1, -0.5, 0.75, -1, 0.5, 0]
# Mesure GERG-2008 du scénario D14, incluse à partir des passages directed.
NORMAL_DENSITY = 0.7174442220849302
INPUTS = {
    "GasLib-582.net": "f76ba873f7e1ef9ece34aed6b70ca619eb7e7b5f39ea9c29236dfd99544f5bf3",
    "GasLib-582.cs": "cbeba2ec201f00839c2653e4ec8e43b2fb37793f1eabc356dd68f21f5cdf98df",
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def finite(v):
    return type(v) in (float, int) and math.isfinite(v)


def level(t):
    i = min(int(t // 7200), 5)
    return LEVELS[i] + (LEVELS[i + 1] - LEVELS[i]) * (t / 7200 - i)


def station_level(mode, t):
    if mode not in ("smooth", "balanced", "directed"):
        return level(t)
    # Interpolation linéaire entre les nœuds à 300 s, même sur les grilles fines.
    a = t // 300 * 300
    frac = (t - a) / 300
    def knot(u):
        return 0.5 * (1 - math.cos(math.tau * u / 43200))
    return (1 - frac) * knot(a) + frac * knot(a + 300)


def commanded_ratios(x):
    return [1.05 + 0.004 * x] * 3 + [1.04 - 0.002 * x, 1.01 + 0.001 * x]


def energy_kwh(samples, j):
    def power(row):
        return row["stations"][j]["shaft_power_w"]
    return math.fsum((b["time_s"] - a["time_s"]) * (power(a) + power(b))
                     for a, b in zip(samples, samples[1:])) / 7_200_000


def assess(run):
    require(run["protocol"] == PROTOCOL["protocol"] and run["inputs"] == INPUTS, "corpus ou protocole")
    dt, dx = run["dt_s"], run["dx_m"]
    require(dt in (300, 150, 75) and dx in (2000, 1000), "grille")
    require(run["threads"] in (1, 2, 4) and run["mode"] in ("active", "regulated", "passive", "split", "smooth", "balanced", "directed"), "mode")
    require(all(finite(run[k]) and run[k] > 0 for k in ("simulate_ms", "init_ms", "cells")), "mesure")
    rows = run["samples"]
    steps = PROTOCOL["duration_s"] // dt
    require(len(rows) == steps + 1 and run["accepted"] == steps, "horizon incomplet")
    nodes = {key: i for i, (key, _, _) in enumerate(run["nodes"])}
    links = {key: (nodes[a], nodes[b]) for key, a, b in run["links"]}
    require(len(nodes) == len(run["nodes"]) == 582 and len(links) == len(run["links"]) == 609,
            "inventaire")
    require(sum(k.startswith("pipe_") for k in links) == 278, "conduites")
    active = run["mode"] != "passive"
    bad_nodes = {}
    pressure_min, pressure_max = math.inf, 0
    cell = mass = sink = ratio = 0
    station_faults = 0
    for i, row in enumerate(rows):
        t = row["time_s"]
        require(t == i * dt, f"instant {i}")
        for key, n in (("pressure_pa", 582), ("flow_kg_s", 609), ("sinks_kg_s", 6)):
            require(len(row[key]) == n and all(map(finite, row[key])), f"{key} à {t}")
        require(all(finite(row[k]) for k in ("linepack_kg", "boundary_kg", "balance_kg", "cell_kg_s"))
                and row["linepack_kg"] > 0 and row["cell_kg_s"] >= 0, f"bilan à {t}")
        cell = max(cell, row["cell_kg_s"])
        mass = max(mass, abs(row["balance_kg"]),
                   abs(row["linepack_kg"] - rows[0]["linepack_kg"] - row["boundary_kg"]))
        x = level(t)
        for q, amp in zip(row["sinks_kg_s"], (0.6, 0.5, -0.3, 0.4, 0.35, 0.25)):
            sink = max(sink, abs(q - 2 - amp * x))
        pressures = row["pressure_pa"]
        pressure_min = min(pressure_min, min(pressures))
        pressure_max = max(pressure_max, max(pressures))
        for (key, lo, hi), p in zip(run["nodes"], pressures):
            gap = max(lo - p if lo is not None else 0, p - hi if hi is not None else 0)
            if gap > 0:
                bad_nodes[key] = max(gap, bad_nodes.get(key, 0))
        require([s["id"] for s in row["stations"]] == STATIONS, f"stations à {t}")
        for s, target in zip(row["stations"], commanded_ratios(station_level(run["mode"], t))):
            q, w = s["inlet_kg_s"], s["shaft_power_w"]
            require(finite(q) and finite(w), f"station à {t}")
            if active:
                a, b = links[s["id"]]
                ratio = max(ratio, abs(pressures[b] - target * pressures[a]))
                if s["compression"] is not True or s["violations"] != 0 or q <= 0 or w <= 0:
                    station_faults += 1
            else:
                require(s["compression"] is False and w == 0, "activité du témoin passif")
    stock = [r["linepack_kg"] for r in rows]
    sensors = {}
    for key in SENSORS:
        series = [r["pressure_pa"][nodes[key]] for r in rows]
        sensors[key] = [min(series), max(series)]
    energy = [energy_kwh(rows, j) for j in range(5)]
    checks = {
        "pressure_positive": pressure_min > 0,
        "sensor_response": max(hi - lo for lo, hi in sensors.values()) >= TOL["minimum_sensor_span_pa"],
        "linepack_response": max(stock) - min(stock) >= TOL["minimum_linepack_span_kg"],
        "withdrawals": sink <= TOL["sink_flow_kg_s"],
        "mass": mass <= TOL["cumulative_balance_kg"] and cell <= TOL["cell_kg_s"],
        "station_operation": station_faults == 0 and ratio <= TOL["station_ratio_residual_pa"],
    }
    return {
        **{k: run[k] for k in ("dt_s", "dx_m", "cells", "init_ms", "simulate_ms", "accepted",
                                "rejected", "stages", "restarts")},
        "checks": checks, "pressure_range_pa": [pressure_min, pressure_max], "sensors_pa": sensors,
        "nodes_outside_bounds": len(bad_nodes), "worst_pressure_gap_pa": max(bad_nodes.values(), default=0),
        "worst_node": max(bad_nodes, key=bad_nodes.get, default=None),
        "sensors_outside_bounds": sorted(set(SENSORS) & bad_nodes.keys()),
        "energy_kwh": energy, "total_kwh": math.fsum(energy), "station_faults": station_faults,
        "min_station_flow_kg_s": [min(r["stations"][i]["inlet_kg_s"] for r in rows) for i in range(5)],
        "ratio_residual_pa": ratio, "sink_error_kg_s": sink, "cell_kg_s": cell,
        "max_mass_residual_kg": mass, "linepack_range_kg": [min(stock), max(stock)],
        "linepack_delta_kg": stock[-1] - stock[0], "boundary_kg": rows[-1]["boundary_kg"],
    }


def compare(a, b):
    """Aux instants communs seulement. L'énergie utilise chaque grille intégrale."""
    by_time = {s["time_s"]: s for s in b["samples"]}
    require(a["dt_s"] % b["dt_s"] == 0, "grilles incompatibles")
    p = q = stock = 0
    for row in a["samples"]:
        other = by_time[row["time_s"]]
        p = max(p, max(abs(x - y) for x, y in zip(row["pressure_pa"], other["pressure_pa"])))
        q = max(q, max(abs(x - y) for x, y in zip(row["flow_kg_s"], other["flow_kg_s"])))
        stock = max(stock, abs(row["linepack_kg"] - other["linepack_kg"]))
    energy = 0
    for i in range(5):
        e, ref = energy_kwh(a["samples"], i), energy_kwh(b["samples"], i)
        if ref > 0:
            energy = max(energy, abs(e - ref) / ref)
        else:
            require(e == ref == 0 and a["mode"] == "passive", "énergie nulle")
    metrics = dict(max_nodal_pressure_difference_pa=p, max_flow_difference_kg_s=q,
                   max_linepack_difference_kg=stock, max_relative_station_energy_difference=energy)
    return {**metrics, "within_limits": all(v <= TOL[k] for k, v in metrics.items())}


def audit(runs, net=None):
    require(runs, "aucune trajectoire")
    constants = ("mode", "threads", "nodes", "links", "inputs", "schedule", "network")
    require(all(r[k] == runs[0][k] for k in constants for r in runs), "expériences incompatibles")
    reports = [assess(r) for r in runs]
    branches = terminals = None
    if net is not None:
        density = NORMAL_DENSITY
        xml = read_network(net, INPUTS, density)
        for report, run in zip(reports, runs):
            require(run.get("density_kg_m3", density) == density, "masse volumique incohérente")
            report["ports"] = check_ports(run, xml, TOL)
        branches = all(r["ports"]["branch_limits_ok"] for r in reports)
        if all(r["ports"]["terminal_limits_ok"] is not None for r in reports):
            terminals = all(r["ports"]["terminal_limits_ok"] for r in reports)
    grids = {}
    for r in runs:
        key = (r["dt_s"], r["dx_m"])
        if key in grids:
            require(grids[key]["samples"] == r["samples"], "répétitions divergentes")
        grids[key] = r
    base = (300, 2000)
    pairs = {"300_150": (base, (150, 2000)), "150_75": ((150, 2000), (75, 2000)),
             "300_75": (base, (75, 2000)), "2000_1000": ((150, 2000), (150, 1000))}
    comparisons = {key: compare(grids[a], grids[b]) for key, (a, b) in pairs.items()
                   if a in grids and b in grids}
    times = [r["simulate_ms"] for r in runs if (r["dt_s"], r["dx_m"]) == base]
    median = statistics.median(times) if times else None
    enough = len(times) >= PROTOCOL["required_repeats"]
    time_ok = median < PROTOCOL["release_median_budget_ms_exclusive"] if enough else None
    complete = comparisons.keys() == pairs.keys()
    numeric = (all(all(r["checks"].values()) for r in reports)
               and all(v["within_limits"] for v in comparisons.values()))
    numerical_pass = runs[0]["mode"] != "passive" and complete and numeric and time_ok is True
    pressures = all(not r["nodes_outside_bounds"] for r in reports)
    return {
        **{k: runs[0][k] for k in ("protocol", "inputs", "network", "schedule", "mode", "threads")},
        "runs": reports, "differences": comparisons, "complete_refinement": complete,
        "numerical_checks": numeric if complete else None, "median_ms": median, "time_ok": time_ok,
        "active_witness_ok": numerical_pass,
        "xml_branch_limits_ok": branches, "xml_terminal_flow_limits_ok": terminals,
        "normal_density_kg_m3": density if net else None,
        "published_node_pressure_bounds_ok": pressures,
        "all_checks_ok": numerical_pass and pressures and branches is True and terminals is True,
    }


if __name__ == "__main__":
    try:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--net", type=Path, help="fichier local GasLib-582.net")
        parser.add_argument("files", nargs="+", type=Path)
        args = parser.parse_args()
        result = audit([json.loads(path.read_text()) for path in args.files], args.net)
        print(json.dumps(result, indent=2, allow_nan=False))
        sys.exit(0 if result["all_checks_ok"] else 1)
    except (OSError, KeyError, TypeError, ValueError, IndexError, ArithmeticError) as err:
        sys.exit(f"Contrôle impossible, {err}")
