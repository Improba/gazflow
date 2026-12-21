"""Rejouer les nominations de restauration sur la CLI, dans Docker."""

import argparse
from bisect import bisect_right
from copy import deepcopy
from functools import partial
from hashlib import file_digest
import json
from math import fsum, isclose
from pathlib import Path
import subprocess
from time import perf_counter

DAY = 86400
HOUR = 3600
HOURS = list(range(HOUR, DAY + 1, HOUR))
SOURCES = ("source_2", "source_4", "source_5", "source_6")
REFERENCE = "source_1"
DEFICIT_TOLERANCE = 2619
TUNING_TOLERANCE = 10
MASS_TOLERANCE = .001
FLOW_TOLERANCE = 1e-9
TRIANGLE = ((0, 0), (18 * HOUR, 1), (DAY, 0))
PLATEAU = ((0, 0), (6 * HOUR, 1), (20 * HOUR, 1), (DAY, 0))
FIELDS = {
    "pressure_pa_abs": 100,
    "inlet_mass_flow_kg_s": .01,
    "outlet_mass_flow_kg_s": .01,
    "linepack_kg": 10,
}


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def read(path):
    return json.loads(path.read_text())


def dump(path, document):
    with path.open("x") as stream:
        json.dump(document, stream, indent=2, allow_nan=False)
        stream.write("\n")


def sha256(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def mass_profiles(request):
    return request["boundary_profiles"]["mass_injection_kg_s"]


def knots(profile):
    require(profile["interpolation"] == "linear", "Interpolation inattendue")
    return tuple((p["time_s"], p["value"]) for p in profile["points"])


def evaluate(points, time):
    require(points[0][0] <= time <= points[-1][0], "Temps hors profil")
    end = bisect_right(points, (time, float("inf")))
    if end == len(points):
        return points[-1][1]
    t0, q0 = points[end - 1]
    t1, q1 = points[end]
    return q0 + (q1 - q0) * (time - t0) / (t1 - t0)


def variant(base, amplitude, nodes=SOURCES, shape=TRIANGLE):
    document = deepcopy(base)
    request = document["request"]
    profiles = mass_profiles(request)
    require(amplitude >= 0 and amplitude <= 120 and set(nodes) <= set(SOURCES),
            "Amplitude ou source hors plage")
    require(request["duration_s"] == DAY and tuple(shape[0]) == (0, 0) and tuple(shape[-1]) == (DAY, 0),
            "Raccord des profils incohérent")
    for node in nodes:
        points = knots(profiles[node])
        require(points[0][0] == 0 and points[-1][0] == DAY and points[0][1] > 0
                and all(q == points[0][1] for _, q in points), node)
        profiles[node]["points"] = [dict(time_s=t, value=evaluate(points, t) + amplitude * weight)
                                    for t, weight in shape]
    return document


def repeat(document, days=2):
    replay = deepcopy(document)
    request = replay["request"]
    require(request["duration_s"] == DAY and days >= 2, "Horizon de répétition incohérent")
    request["duration_s"] = days * DAY
    request["output_times_s"] = list(range(HOUR, days * DAY + 1, HOUR))
    for profiles in request["boundary_profiles"].values():
        for profile in profiles.values():
            points = knots(profile)
            require(points[0] == (0, points[-1][1]) and points[-1][0] == DAY, "Raccord non continu")
            profile["points"] += [dict(time_s=day * DAY + t, value=q)
                                  for day in range(1, days) for t, q in points[1:]]
    return replay


def fixed(document, seconds):
    reference = deepcopy(document)
    step = reference["request"]["solver_options"]["step_control"]
    step.update(adaptive=False, max_seconds=seconds)
    return reference


def equilibrium_probe(document):
    probe = deepcopy(document)
    request = probe["request"]
    request["duration_s"] = HOUR
    request["output_times_s"] = [HOUR]
    for profiles in request["boundary_profiles"].values():
        for profile in profiles.values():
            value = knots(profile)[0][1]
            profile["points"] = [dict(time_s=t, value=value) for t in (0, HOUR)]
    return probe


def run(engine, directory, name, document):
    input_path = directory / f"{name}-in.json"
    output_path = directory / f"{name}-out.json"
    log_path = directory / f"{name}-stderr.log"
    dump(input_path, document)
    with output_path.open("xb") as stream, log_path.open("xb") as log:
        start = perf_counter()
        code = subprocess.run([engine, "run", input_path], stdout=stream, stderr=log,
                              timeout=360).returncode
        elapsed = perf_counter() - start
    require(code in (0, 3), f"{name}: CLI {code}, {log_path.read_text()}")
    response = read(output_path)
    response["result"].pop("run_id")
    meta = dict(cli_seconds=elapsed, code=code, input_sha256=sha256(input_path),
                output_sha256=sha256(output_path))
    return response, meta


def extrema(current, v, t):
    if current is None:
        return dict(min=v, min_s=t, max=v, max_s=t)
    if v < current["min"]:
        current.update(min=v, min_s=t)
    if v > current["max"]:
        current.update(max=v, max_s=t)
    return current


def review(document, network, response):
    result = response["result"]
    request = document["request"]
    require(document["network_sha256"] == network["network_sha256"] == response["network_sha256"]
            == result["model_stamp"]["network_sha256"], "Empreinte réseau différente")
    nodes = network["network"]["nodes"]
    edges = network["network"]["edges"]
    summary = result["summary"]
    limits = summary["node_pressure_limits"]
    rows = result["accepted_steps"]
    require(len(nodes) == limits["bounded_nodes"] == 135 and result["output_mode"] == "all_steps"
            and len(rows) == result["accepted_step_count"] == summary["accepted_steps"]
            == limits["coverage"]["complete"], "Couverture incomplète")
    source_profiles = request["boundary_profiles"]["pressure_pa_abs"]
    require(set(source_profiles) == {REFERENCE}, "Autre source de pression")
    stations = request["initial"]["conditions"]["stations"]
    require(len(stations) == 29 and all(v["command"] == "forced_bypass" for v in stations.values()),
            "Commandes de départ différentes")
    profiles = {node: knots(profile) for node, profile in mass_profiles(request).items()}
    residual = demand_error = pressure_error = 0
    pressure_margin = flow_margin = float("inf")
    flow_limit = None
    exchanges = {node: None for node in (REFERENCE, *SOURCES, "source_3")}
    steps_in_bypass = True
    for row in rows:
        time = row["time_s"]
        p = row["pressure_pa_abs"]
        pressure_error = max(pressure_error, abs(p[REFERENCE] - evaluate(knots(source_profiles[REFERENCE]), time)))
        net = dict.fromkeys(p, 0.)
        for edge in edges:
            net[edge["from"]] += row["inlet_mass_flow_kg_s"][edge["id"]]
            net[edge["to"]] -= row["outlet_mass_flow_kg_s"][edge["id"]]
        steps_in_bypass &= set(row["compressor_stations"]) == set(stations) and all(
            station["mode"] == "bypass" for station in row["compressor_stations"].values())
        for node in nodes:
            name = node["id"]
            bounds = node["pressure_bounds_pa_abs"]
            pressure_margin = min(pressure_margin, p[name] - bounds["min"], bounds["max"] - p[name])
            flow = net[name]
            if name in exchanges:
                exchanges[name] = extrema(exchanges[name], flow, time)
            bounds = node.get("mass_flow_bounds_kg_s")
            if bounds:
                margin = min(flow - bounds["min"], bounds["max"] - flow)
                if margin < flow_margin:
                    flow_margin = margin
                    flow_limit = dict(node=name, time_s=time, margin_kg_s=margin, flow_kg_s=flow)
            if name != REFERENCE:
                target = evaluate(profiles[name], time) if name in profiles else 0.
                residual = max(residual, abs(flow - target))
                if target < 0:
                    demand_error = max(demand_error, abs(flow - target))
    if rows:
        require(abs(pressure_margin - limits["minimum"]["margin_pa"]) <= 1e-6,
                "Marge indépendante différente")
    initial = summary["initial"]["linepack_kg"]["min"]["value"]
    final = rows[-1]["linepack_kg"] if rows else initial
    complete = result["status"] == "converged" and result["last_accepted_time_s"] == request["duration_s"]
    admissible = (complete and pressure_margin > 0 and limits["violated_steps"] == 0
                  and flow_margin >= -FLOW_TOLERANCE and pressure_error <= 1e-6
                  and steps_in_bypass and residual <= FLOW_TOLERANCE
                  and summary["residual"]["coverage"]["complete"] == len(rows)
                  and abs(summary["residual"]["signed_kg"]) <= MASS_TOLERANCE
                  and result["initial_equilibrium"]["is_equilibrium"])
    minima = summary["accepted"]["linepack_kg"]["min"]
    return dict(status=result["status"], reason=result.get("reason"), complete=complete, admissible=admissible,
                last_s=result["last_accepted_time_s"], steps=len(rows), initial_stock_kg=initial,
                final_stock_kg=final, delta_stock_kg=final-initial, min_stock=minima,
                final_balance_kg=summary["residual"]["signed_kg"],
                sum_abs_balance_kg=summary["residual"]["absolute_kg"], limits=limits,
                nodal_flow_limit=flow_limit, max_nodal_continuity_gap_kg_s=residual,
                max_delivery_gap_kg_s=demand_error, max_reference_pressure_gap_pa=pressure_error,
                all_steps_bypass=steps_in_bypass, source_exchanges_kg_s=exchanges, mesh=result["mesh"])


def propose(low, high):
    x, y = low
    a, b = high
    require(x < a and y < 0 < b, "Racine hors intervalle")
    guess = x - y * (a - x) / (b - y)
    if min(guess - x, a - guess) < .001 * (a - x):
        return (x + a) / 2
    return guess


def search(compute, baseline):
    families = (("triangle", SOURCES, TRIANGLE), ("plateau", SOURCES, PLATEAU),
                ("triangle-sans-source4", ("source_2", "source_5", "source_6"), TRIANGLE))
    trials = []
    for family, nodes, shape in families:
        low = (0, baseline)
        high = None
        ceiling = 120
        amplitude = 30
        for _ in range(12):
            name = f"essai-{len(trials) + 1:02d}"
            candidate = compute(name, amplitude, nodes, shape)
            trials.append(dict(name=name, family=family, nodes=nodes, amplitude_kg_s=amplitude, **candidate))
            delta = candidate["delta_stock_kg"]
            if candidate["admissible"]:
                if abs(delta) <= TUNING_TOLERANCE:
                    return trials, amplitude, nodes, shape
                if delta < 0:
                    low = (amplitude, delta)
                else:
                    high = (amplitude, delta)
            else:
                ceiling = amplitude
                if high:
                    break
            if high:
                amplitude = propose(low, high)
            elif amplitude == ceiling:
                if ceiling - low[0] < .05:
                    break
                amplitude = (ceiling + low[0]) / 2
            else:
                amplitude = min(ceiling, 2 * amplitude)
    return trials, None, None, None


def difference(left, right, key):
    if key == "linepack_kg":
        return dict(absolute=abs(left[key] - right[key]), signed=left[key] - right[key])
    require(left[key].keys() == right[key].keys(), key)
    magnitude, point = max((abs(left[key][point] - val), point) for point, val in right[key].items())
    return dict(absolute=magnitude, point=point, signed=left[key][point] - right[key][point])


def compare(left, right, fraction):
    left_rows = [r for r in left if r["time_s"] in HOURS]
    right_rows = [r for r in right if r["time_s"] in HOURS]
    require([r["time_s"] for r in left_rows] == [r["time_s"] for r in right_rows] == HOURS,
            "Arrêts horaires incomplets")
    gaps = {}
    for key in FIELDS:
        values = [dict(time_s=l["time_s"], **difference(l, r, key)) for l, r in zip(left_rows, right_rows, strict=True)]
        gaps[key] = max(values, key=lambda gap: gap["absolute"])
        gaps[key]["threshold"] = FIELDS[key] * fraction
    return dict(passed=all(gap["absolute"] <= gap["threshold"] for gap in gaps.values()), gaps=gaps)


def main(cli, output, engine):
    start = perf_counter()
    base_file = cli / "r10-53.json"
    net_file = cli / "net135.json"
    base = read(base_file)
    network = read(net_file)
    request = base["request"]
    profiles = mass_profiles(request)
    require(request["network_id"] == "GasLib-135" and request["duration_s"] == DAY
            and request["output_times_s"] == HOURS and request["gerg_isothermal_table"] is True
            and request["initial"]["conditions"]["pressure_pa_abs"] == {REFERENCE: 5.3e6}
            and knots(request["boundary_profiles"]["pressure_pa_abs"][REFERENCE]) ==
            ((0, 5.3e6), (DAY / 2, 5.3e6), (DAY, 5.3e6))
            and len(profiles) == 104 and sum(knots(v)[0][1] < 0 for v in profiles.values()) == 99,
            "Témoin inattendu")
    base_output = cli / "r10-53-out.json"
    baseline = review(base, network, read(base_output))
    require(baseline["admissible"] and isclose(baseline["delta_stock_kg"], -2619046, abs_tol=1),
            f"Déficit du témoin inattendu: {baseline}")
    execute = partial(run, engine, output)

    def checked(name, document):
        response, meta = execute(name, document)
        info = review(document, network, response)
        require(info["initial_stock_kg"] == baseline["initial_stock_kg"], "Stock initial différent")
        info.update(meta)
        print(name, info["status"], info["delta_stock_kg"], info["admissible"],
              info["limits"]["minimum"], meta["cli_seconds"], flush=True)
        return response["result"]["accepted_steps"], info

    def compute(name, amplitude, nodes, shape):
        return checked(name, variant(base, amplitude, nodes, shape))[1]

    search_started = perf_counter()
    trials, amplitude, nodes, shape = search(compute, baseline["delta_stock_kg"])
    report = dict(provenance=dict(engine_sha256=sha256(engine), network_file_sha256=sha256(net_file),
                                  network_sha256=base["network_sha256"], base_file_sha256=sha256(base_file),
                                  base_output_sha256=sha256(base_output)), baseline=baseline,
                  trials=trials, search_seconds=perf_counter() - search_started)
    dump(output / "recherche.json", report)
    require(amplitude is not None, "Aucun candidat calibré. Voir recherche.json")
    selected = variant(base, amplitude, nodes, shape)
    rows, adaptive = checked("retenu", selected)
    rows150, fixed150 = checked("fixe150", fixed(selected, 150))
    rows75, fixed75 = checked("fixe75", fixed(selected, 75))
    for seconds, grid in ((150, rows150), (75, rows75)):
        require([r["time_s"] for r in grid] == list(range(seconds, DAY + 1, seconds)), "Pas fixe non tenu")
    replay_rows, replay = checked("deux-jours", repeat(selected))
    probe_rows, probe = checked("equilibre", equilibrium_probe(base))
    require(probe["admissible"] and abs(probe["delta_stock_kg"]) < MASS_TOLERANCE, "État de départ non confirmé")
    end = rows75[-1]
    replay_day_one = next(r for r in replay_rows if r["time_s"] == DAY)
    require(replay_day_one == rows[-1], "La première journée du rejeu a changé")
    report.update(selected=dict(amplitude_kg_s=amplitude, sources=nodes, shape=shape,
                                extra_prescribed_injection_kg=amplitude * len(nodes) * fsum(
                                    (b - a) * (x + y) / 2 for (a, x), (b, y) in zip(shape, shape[1:]))),
                  runs=dict(adaptive=adaptive, fixed150=fixed150, fixed75=fixed75, replay=replay, probe=probe),
                  b13=dict(fixed150_vs75=compare(rows150, rows75, .25), adaptive_vs75=compare(rows, rows75, 1)),
                  terminal_vs_equilibrium={key: difference(end, probe_rows[-1], key) for key in FIELDS},
                  restoration_met=all(run["admissible"] and abs(run["delta_stock_kg"]) <= DEFICIT_TOLERANCE
                                      for run in (adaptive, fixed150, fixed75)),
                  campaign_seconds=perf_counter() - start)
    report["runs"]["replay"]["day_two_stock_change_kg"] = replay["final_stock_kg"] - replay_day_one["linepack_kg"]
    dump(output / "resultats.json", report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path, help="Répertoire des trois entrées du témoin")
    parser.add_argument("output", type=Path, help="Répertoire vide pour les résultats bruts")
    parser.add_argument("engine", type=Path, help="Exécutable de la CLI")
    args = parser.parse_args()
    main(args.cli, args.output, args.engine.resolve())
