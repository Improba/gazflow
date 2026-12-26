"""Audit one absolute pressure bound on a factorial set of offline transient runs."""
import argparse
from copy import deepcopy
import hashlib
from itertools import product
import json
import math
from pathlib import Path
import subprocess
import sys


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique(pairs):
    obj = {}
    for key, value in pairs:
        require(key not in obj, f"clé dupliquée {key}")
        obj[key] = value
    return obj


def number(x):
    require(type(x) in (float, int) and math.isfinite(x), "nombre fini requis")
    return x


def encode(data):
    return json.dumps(data, sort_keys=True, allow_nan=False).encode()


def run(engine, request):
    p = subprocess.run([engine, "run", "-"], input=encode(request),
                       capture_output=True, check=False)
    if p.returncode:
        reason = p.stderr.decode(errors="replace").strip()
        if p.returncode == 3 and p.stdout:
            reason = json.loads(p.stdout, object_pairs_hook=unique)["result"].get("reason")
        raise ValueError(f"calcul refusé ({p.returncode}) {str(reason)[:500]}")
    return json.loads(p.stdout, object_pairs_hook=unique)


def event_trace(req, result, previous):
    """Keep actual firing brackets and delays, including actions beyond the horizon."""
    declared = {e["id"]: e for e in req.get("conditional_events", [])}
    horizon = req["duration_s"]
    trace = []
    for event in result.get("events", []):
        key = event["event_id"]
        rule = declared[key]
        start = number(event["bracket_start_s"])
        end = number(event["trigger_time_s"])
        action = number(event["action_time_s"])
        require(previous.get(end) == start and event["tolerance_met"] is True
                and end - start <= number(rule["time_tolerance_s"])
                and (not trace or trace[-1]["trigger_time_s"] <= end),
                "franchissement incohérent")
        require(action == end + number(rule.get("delay_s", 0))
                and (action > horizon or action in previous), "date d'action incohérente")
        trace.append(dict(event_id=key, bracket_start_s=start, trigger_time_s=end,
                          action_time_s=action))
    return trace


def consistent_history(grids, horizon):
    """Compare the regimes of all grids of one physical scenario."""
    require(all(g["station_equations"] == grids[0]["station_equations"] for g in grids),
            "régimes de station différents entre grilles")
    traces = [g["events"] for g in grids]
    require(all(len(t) == len(traces[0]) for t in traces), "nombre de déclenchements différent")
    for group in zip(*traces, strict=True):
        require(len({e["event_id"] for e in group}) == 1
                and max(e["bracket_start_s"] for e in group) < min(e["trigger_time_s"] for e in group),
                "déclenchements incompatibles entre grilles")
    # Compare the order of the actions (including coincidences) independently of trigger order.
    def order(trace):
        dates = sorted({e["action_time_s"] for e in trace if e["action_time_s"] < horizon})
        ranks = {t: i for i, t in enumerate(dates)}
        return [ranks[t] if t < horizon else ("end" if t == horizon else "later")
                for t in (e["action_time_s"] for e in trace)]
    require(all(order(t) == order(traces[0]) for t in traces),
            "ordre ou horizon des actions différent")


def extreme(response, study, node, side):
    """Use every accepted endpoint. Never silently interpolate missing samples."""
    req = study["request"]
    require(response["schema_version"] == "gazflow-calculation-result/v1"
            and response["kind"] == "transient", "format de résultat")
    require(response["network_sha256"] == study["network_sha256"]
            and response["network_id"] == req["network_id"], "réseau différent")
    result = response["result"]
    require(result["status"] == "converged", f'calcul {result["status"]}')
    require(result.get("calendar_origin") == req.get("calendar_origin"), "calendrier différent")
    require(result["units"]["pressure"] == "Pa"
            and result["units"]["pressure_basis"] == "absolute", "Pa absolus requis")
    require(result["output_mode"] == "all_steps", "publication partielle")
    require(not result.get("step_reductions"), "réduction du pas imposé")
    monitoring = result.get("conditional_monitoring")
    require(not req.get("conditional_events") or monitoring is not None,
            "surveillance des événements absente")
    if monitoring is not None:
        require(monitoring["status"] == "sampled" and not monitoring["unresolved_intervals"],
                "franchissement non résolu")
    stamp = result["model_stamp"]
    require(stamp["network_sha256"] == study["network_sha256"]
            and stamp["model_options"]["pipe_storage"] == req["model_options"]["pipe_storage"],
            "estampille différente")
    grid = req["solver_options"]["step_control"]
    actual = stamp["solver_options"]["step_control"]
    require(actual["max_seconds"] == grid["max_seconds"] and actual["adaptive"] is False
            and result["mesh"]["max_cell_length_m"] == req["closure"]["max_cell_length_m"],
            "grille différente")
    steps = result["accepted_steps"]
    horizon = req["duration_s"]
    require(steps and len(steps) == number(result["accepted_step_count"])
            and number(result["last_accepted_time_s"]) == horizon, "horizon incomplet")
    last = 0
    values = []
    previous = {}
    previous_modes = None
    for sample in steps:
        time = number(sample["time_s"])
        require(last < time <= horizon and time - last <= grid["max_seconds"] + 1e-8,
                "date manquante ou non croissante")
        # The offline envelope reports station regimes at endpoints only.
        # A reversal between two observations cannot be timed from this evidence.
        previous[time] = last
        modes = {key: value["active_equation"]
                 for key, value in sample["compressor_stations"].items()}
        require(not {"below_suction", "bypass_closed"}.intersection(modes.values())
                and (previous_modes is None or modes == previous_modes),
                f"bascule de station entre {last} et {time} s")
        previous_modes = modes
        pressure = number(sample["pressure_pa_abs"][node])
        require(pressure > 0, "pression absolue invalide")
        values.append((pressure, time))
        last = time
    require(last == horizon, "date finale absente")
    require(all(t == 0 or t in previous for t in req.get("output_times_s", [])),
            "date de restitution absente")
    p, t = (min if side == "min" else max)(values, key=lambda v: v[0])
    return dict(pressure_pa_abs=p, time_s=t, steps=len(steps),
                events=event_trace(req, result, previous), station_equations=previous_modes,
                version=stamp["version"], boundaries_sha256=stamp["boundaries_sha256"])


def difference(values, axis):
    """Reject departures from monotone contraction above a rounding tolerance."""
    a, b, c = values
    d1, d2 = b - a, c - b
    if abs(d2) > 1e-5:
        require(d1 * d2 > 0 and abs(d2) < abs(d1),
                f"{axis}, écarts non décroissants ou oscillants")
    return abs(d2)


def assess(cases, sign, limit, sensor):
    for c in cases:
        c["margin_pa"] = sign * (c["pressure_pa_abs"] - limit)
        w = c["time_difference_pa"] + c["space_difference_pa"] + sensor
        c["lower_pa"] = number(c["margin_pa"] - w)
        c["upper_pa"] = number(c["margin_pa"] + w)
    low = min(cases, key=lambda c: c["lower_pa"])
    high = max(cases, key=lambda c: c["upper_pa"])
    decision = ("satisfied" if low["lower_pa"] >= 0 else
                "violated" if high["upper_pa"] < 0 else "uncertain")
    nominal = cases[0]
    def variation(key):
        return max(abs(c["margin_pa"] - nominal["margin_pa"]) for c in cases
                   if c[key] == nominal[key])
    return dict(decision=decision, nominal_margin_pa=nominal["margin_pa"],
                temperature_effect_pa=variation("pipe_storage"),
                storage_effect_pa=variation("temperature_k"),
                lower_pa=low["lower_pa"], lower_case=low["id"],
                upper_pa=high["upper_pa"], upper_case=high["id"])


def sequence(values, lengths):
    require(isinstance(values, list) and len(values) in lengths
            and all(number(x) > 0 for x in values)
            and all(x > y for x, y in zip(values, values[1:])), "grilles décroissantes requises")
    return values


def campaign(spec, study, solve):
    require(set(spec) == {"study", "node", "side", "limit_pa_abs", "sensor_pa",
                          "max_seconds", "max_cell_length_m", "temperature_k", "pipe_storage"},
            "champs du plan incorrects")
    require(study["schema_version"] == "gazflow-calculation/v1"
            and study["kind"] == "transient", "calcul transitoire requis")
    req = study["request"]
    require(number(req["duration_s"]) > 0 and req["delivery"] == "batch", "durée ou livraison")
    requested = req.get("output_times_s", [])
    require(isinstance(requested, list) and all(0 <= number(t) <= req["duration_s"] for t in requested)
            and len(requested) == len(set(requested)), "dates de restitution invalides")
    require(isinstance(spec["node"], str) and spec["node"] and spec["side"] in ("min", "max"),
            "nœud ou sens incorrect")
    limit, sensor = number(spec["limit_pa_abs"]), number(spec["sensor_pa"])
    require(limit > 0 and sensor >= 0, "seuil ou précision hors domaine")
    times = sequence(spec["max_seconds"], (3,))
    lengths = sequence(spec["max_cell_length_m"], (1, 3))
    temps, laws = spec["temperature_k"], spec["pipe_storage"]
    for axis in (temps, laws):
        require(isinstance(axis, list) and axis and len(set(axis)) == len(axis),
                "axe vide ou doublon")
    require(all(number(t) > 0 for t in temps) and
            all(law in ("isothermal", "thermal_relaxation", "isentropic") for law in laws),
            "température ou loi invalide")
    report = dict(schema_version="gazflow-pressure-audit/v1", spec=spec,
                  study_sha256=hashlib.sha256(encode(study)).hexdigest(),
                  network_sha256=study["network_sha256"], space_checked=len(lengths) == 3,
                  decision="insufficient", cases=[], failures=[])
    # Compare each axis at the finest level of the other. Reuse the one common run.
    grids = [(s, lengths[-1]) for s in times] + [(times[-1], m) for m in lengths[:-1]]
    versions = set()
    boundaries = {}
    for i, (temp, law) in enumerate(product(temps, laws)):
        case = dict(id=i, temperature_k=temp, pipe_storage=law, grids=[])
        report["cases"].append(case)
        for dt, dx in grids:
            source = deepcopy(study)
            r = source["request"]
            # Requested dates also define mandatory knots of the hydraulic schedule.
            r["output_mode"] = "all_steps"
            r["closure"].update(temperature_k=temp, max_cell_length_m=dx)
            r.setdefault("model_options", {})["pipe_storage"] = law
            r.setdefault("solver_options", {}).setdefault("step_control", {}).update(
                adaptive=False, max_seconds=dt)
            point = dict(max_seconds=dt, max_cell_length_m=dx,
                         input_sha256=hashlib.sha256(encode(source)).hexdigest())
            case["grids"].append(point)
            try:
                point.update(extreme(solve(source), source, spec["node"], spec["side"]))
                # The boundary stamp includes temperature and mesh, not storage or time step.
                stamp = point["boundaries_sha256"]
                require(isinstance(stamp, str) and len(stamp) == 64
                        and all(c in "0123456789abcdef" for c in stamp)
                        and boundaries.setdefault((temp, dx), stamp) == stamp,
                        "conditions aux limites différentes à température et maille fixées")
                versions.add(point["version"])
            except (ValueError, KeyError, TypeError, OSError, OverflowError) as exc:
                point["failure"] = str(exc)
                report["failures"].append(dict(case=i, grid=len(case["grids"]) - 1, reason=str(exc)))
        if any("failure" in g for g in case["grids"]):
            continue
        p = [g["pressure_pa_abs"] for g in case["grids"]]
        try:
            consistent_history(case["grids"], req["duration_s"])
            require(case["grids"][0]["steps"] < case["grids"][1]["steps"]
                    < case["grids"][2]["steps"], "temps, aucun raffinement effectif")
            case.update(pressure_pa_abs=p[2], time_s=case["grids"][2]["time_s"],
                        time_difference_pa=difference(p[:3], "temps"),
                        space_difference_pa=difference(p[3:] + [p[2]], "espace")
                        if len(lengths) == 3 else 0)
        except ValueError as exc:
            report["failures"].append(dict(case=i, reason=str(exc)))
    if len(versions) > 1:
        report["failures"].append(dict(reason="versions moteur différentes"))
    if not report["failures"]:
        report.update(assess(report["cases"], 1 if spec["side"] == "min" else -1, limit, sensor))
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plan", type=Path)
    parser.add_argument("--engine", default="gazflow-back")
    args = parser.parse_args()
    try:
        spec = json.loads(args.plan.read_bytes(), object_pairs_hook=unique)
        study = json.loads((args.plan.parent / spec["study"]).read_bytes(), object_pairs_hook=unique)
        result = campaign(spec, study, lambda x: run(args.engine, x))
        print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
        return 3 if result["decision"] == "insufficient" else 0
    except (OSError, KeyError, ValueError, TypeError, OverflowError) as exc:
        print(f"Entrée invalide ({exc})", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
