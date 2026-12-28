"""Contrôles du régime permanent R08 à partir du corpus et des champs GazFlow."""
from collections import Counter
import importlib.util
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[6] / "scripts/r08-4197"))
from islands import kind
from read import bar, check, corpus, value, verify_fields
from structural import load

P_TOL = 1.0
Q_TOL = 1e-8
FLOW_UNIT = "1000m_cube_per_hour"
REQUIRED_REGULATION = ("controlValve_28", "controlValve_100", "controlValve_110")
NETWORK_SHA = "36f8a93e900f3fe76266296f1733921eefb5b258d61e1cf510bd2502d5662683"


def cdf_audit(groups, links, conditions, result):
    choices, departures, absent = {}, [], []
    closed = set(conditions["closed_elements"])
    for group in groups:
        decision = group.findall("{*}decision")[0]
        group_id = group.get("id")
        choices[group_id] = decision.get("id")
        for entry in decision:
            key = entry.get("id")
            if key not in links:
                absent.append(key)
                continue
            equipment = kind(entry)
            expected = entry.attrib
            if equipment == "valve":
                command = {"command": "closed" if key in closed else "open"}
            else:
                field = "regulation" if equipment == "controlValve" else "stations"
                command = conditions[field][key]
            mode = command["command"]
            stopped = mode in {"closed", "forced_closed", "stopped"}
            bypass = mode in {"forced_bypass", "directed_bypass"}
            differences = []
            if stopped != (expected["value"] == "0"):
                differences.append("open")
            if expected.get("mode") == "active" and mode != "in_service":
                differences.append("active_service")
            if expected.get("mode") == "bypass" and not bypass:
                differences.append("internal_bypass")
            flow = result["flow"][key]
            if expected.get("flowDirection") in {"0", "1"}:
                sign = 1 if expected["flowDirection"] == "0" else -1
                if sign * flow < -Q_TOL:
                    differences.append("observed_direction")
            if differences:
                departures.append(dict(group=group_id, object=key, published=expected,
                                       effective=command, flow_kg_s=flow, differences=differences))
    return dict(choices=choices, absent=absent, departures=departures,
                changed_groups=len({entry["group"] for entry in departures}))


def strict_cuts(folder):
    nodes, links, rates, groups = load(folder)
    path = Path(__file__).resolve().parents[1] / "repair/audit.py"
    spec = importlib.util.spec_from_file_location("repair_local", path)
    repair = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(repair)
    area, area_with_413, graphs, _ = repair.decision_graphs(links, groups)
    sources = {key for key, flow in rates.items() if flow < 0}
    withdrawals = {key for key, flow in rates.items() if flow > 0}
    check(len(nodes) == 4197 and len(links) == 4466, "couverture structurelle")
    return dict(area_nodes=len(area), with_413_nodes=len(area_with_413),
                outside_strict=sorted(withdrawals - repair.reach(graphs[None], sources)),
                outside_activated=sorted(withdrawals - repair.reach(
                    graphs["controlValve_110", "controlValve_28"], sources)))


def bound_points(nodes, links, state, conditions, common_density, *, mesh_m=2000):
    """Valeurs mesurées et bornes XML, converties dans les unités du noyau."""
    def rows(object_id, bounds, measured, low, high, tolerance):
        yield (object_id, bounds + "/min", measured, low, -1, tolerance)
        yield (object_id, bounds + "/max", measured, high, 1, tolerance)

    def above(object_id, field, measured, limit):
        return (object_id, field, measured, limit, 1, P_TOL)

    p, q, injections = (state[field] for field in ("p", "flow", "injection"))
    closed = set(conditions["closed_elements"])
    for key, node in nodes.items():
        yield from rows(key, "/pressure_bounds_pa_abs", p[key],
                        bar(node, "pressureMin"), bar(node, "pressureMax"), P_TOL)
        if node.find("{*}flowMin") is not None:
            rho = value(node, "normDensity", "kg_per_m_cube") if kind(node) == "source" else common_density
            lo, hi = (value(node, field, FLOW_UNIT) * rho / 3.6 for field in ("flowMin", "flowMax"))
            if kind(node) == "sink":
                lo, hi = -hi, -lo
            yield from rows(key, "/mass_flow_bounds_kg_s", injections[key], lo, hi, Q_TOL)

    for key, edge in links.items():
        category = kind(edge)
        lo, hi = (value(edge, field, FLOW_UNIT) * common_density / 3.6
                  for field in ("flowMin", "flowMax"))
        from_p, to_p = p[edge.get("from")], p[edge.get("to")]
        yield from rows(key, "/mass_flow_bounds_kg_s", q[key], lo, hi, Q_TOL)
        if category == "pipe":
            faces = state["internal"][key]
            check(len(faces) + 1 == math.ceil(value(edge, "length", "km") * 1000 / mesh_m)
                  and all(math.isfinite(face) and face > 0. for face in faces), f"mailles de {key}")
            yield above(key, "/pressure_max_pa_abs", max(from_p, to_p, *faces), bar(edge, "pressureMax"))
        if category == "valve" and key in closed:
            yield above(key, "/max_differential_pa", abs(from_p - to_p),
                        bar(edge, "pressureDifferentialMax"))
        if category == "controlValve" and conditions["regulation"][key]["command"] == "in_service" and q[key] > Q_TOL:
            loss = 0.
            for side in ("In", "Out"):
                if edge.find("{*}pressureLoss" + side) is not None:
                    loss += bar(edge, "pressureLoss" + side)
                else:
                    check(float(edge.find("{*}dragFactor" + side).get("value")) == 0., f"traînée de {key}")
            yield (key, "/limits/inlet_min_pressure_pa_abs", from_p, bar(edge, "pressureInMin"), -1, P_TOL)
            yield above(key, "/limits/outlet_max_pressure_pa_abs", to_p, bar(edge, "pressureOutMax"))
            yield from rows(key, "/differential_bounds_pa", from_p - to_p - loss,
                            bar(edge, "pressureDifferentialMin"), bar(edge, "pressureDifferentialMax"), P_TOL)


def violations(points, edits):
    bounds = {(row[0], row[1]): row[2:] for row in points}
    adjusted = {}
    for edit in edits:
        key = edit["object"], edit["path"]
        check(key in bounds and key not in adjusted, f"édition non applicable {key}")
        _, original, side, _ = bounds[key]
        check(math.isclose(edit["before"], original, rel_tol=0, abs_tol=1e-8)
              and math.isfinite(edit["after"]) and side * (edit["after"] - original) > 0,
              f"bornes éditées {key}")
        adjusted[key] = edit["after"]
    result = []
    for (key, path), (observed, original, side, tolerance) in sorted(bounds.items()):
        bound = adjusted.get((key, path), original)
        if side * (observed - bound) > tolerance:
            result.append(dict(object=key, path=path, before=bound, observed=observed, direction=side))
    return result


def friction_weight(flow, diameter, roughness):
    viscosity = 1.1e-5
    laminar = 16. * math.pi * diameter * viscosity
    reynolds = 4. * abs(flow) / (math.pi * diameter * viscosity)
    if reynolds <= 2000.:
        return laminar
    low, high = 0., 64.
    for _ in range(55):
        inverse = (low + high) / 2.
        if inverse + 2. * math.log10(roughness / (3.7 * diameter) + 2.51 * inverse / reynolds) < 0:
            low = inverse
        else:
            high = inverse
    turbulent = abs(flow) / ((low + high) / 2.)**2
    t = min(1., (reynolds - 2000.) / 2000.)
    blend = t**3 * (10. - 15. * t + 6. * t**2)
    return laminar + blend * (turbulent - laminar)


def pipe_residual(nodes, links, result, *, mesh_m=2000):
    worst = (0., "")
    count = 0
    check(result["pipe_density"].keys() == result["internal"].keys(), "couverture EOS des conduites")
    for key, inner in result["internal"].items():
        edge = links[key]
        from_id, to_id = edge.get("from"), edge.get("to")
        pressures = [result["p"][from_id], *inner, result["p"][to_id]]
        density = result["pipe_density"][key]
        cells = len(pressures) - 1
        check(cells == math.ceil(value(edge, "length", "km") * 1000 / mesh_m),
              f"maillage de {key}")
        check(len(density) == cells and all(math.isfinite(x) and x > 0. for x in density),
              f"densités de {key}")
        length = value(edge, "length", "km") * 1000 / cells
        diameter = value(edge, "diameter", "mm") / 1000
        roughness = value(edge, "roughness", "mm") / 1000
        elevation = (value(nodes[to_id], "height", "m") - value(nodes[from_id], "height", "m")) / cells
        area = math.pi * diameter**2 / 4.
        q = result["flow"][key]
        weight = friction_weight(q, diameter, roughness)
        for left, right, rho in zip(pressures, pressures[1:], density):
            mean = (2. / 3.) * (left + right - left * right / (left + right))
            chi = mean / rho
            slope = 2. * 9.80665 * elevation / chi
            effective = length * math.expm1(slope) / slope if slope else length
            loss = chi * effective * weight * q / (diameter * area**2)
            residual = ((left - right) * (left + right) - right**2 * math.expm1(slope) - loss) / (left + right)
            worst = max(worst, (abs(residual), key))
            count += 1
    counts = {2000: 4292, 1000: 5970, 500: 10493, 250: 18660, 125: 35307}
    check(count == counts.get(mesh_m) and worst[0] <= .1,
          f"équation des conduites {worst}")
    return dict(cells=count, maximum_error_pa=worst[0], location=worst[1])


def hydraulic_service(nodes, links, nominated, result, conditions, *, mesh_m=2000):
    p, q, injection, rho = (result[k] for k in ("p", "flow", "injection", "density"))
    verify_fields(p, nodes, positive=True)
    verify_fields(q, links)
    verify_fields(injection, nodes)
    exits = {key for key, node in nodes.items() if kind(node) == "sink"}
    verify_fields(rho, exits, positive=True)
    pipes = {key for key, edge in links.items() if kind(edge) == "pipe"}
    check(result["internal"].keys() == pipes, "couverture des conduites")
    residual = {key: [flow] for key, flow in injection.items()}
    closure_errors = []
    for key, edge in links.items():
        tail, head = edge.get("from"), edge.get("to")
        residual[tail].append(-q[key])
        residual[head].append(q[key])
        category = kind(edge)
        command = conditions["regulation"].get(key, conditions["stations"].get(key, {})).get("command")
        if key in conditions["closed_elements"] or command in {"forced_closed", "stopped"}:
            if abs(q[key]) > Q_TOL:
                closure_errors.append(key)
        elif category in {"shortPipe", "valve"} or command in {"forced_bypass", "directed_bypass"}:
            if abs(p[tail] - p[head]) > P_TOL:
                closure_errors.append(key)
    worst = max(abs(math.fsum(terms)) for terms in residual.values())
    throughput = math.fsum(flow for flow in injection.values() if flow > 0.)
    net = math.fsum(injection.values())
    expected = {}
    for key, node in nodes.items():
        if key in nominated:
            if kind(node) == "source":
                density = value(node, "normDensity", "kg_per_m_cube")
                expected[key] = nominated[key] * density
            else:
                expected[key] = -nominated[key] * rho[key]
        else:
            expected[key] = 0.
    service = max(abs(injection[key] - expected[key]) for key in nodes)
    volume = max(abs(-injection[key] / rho[key] - nominated[key]) * 3600 for key in exits)
    refs = {key: [imposed, p[key], injection[key] - expected[key]]
            for key, imposed in conditions["pressure_pa_abs"].items()}
    reference_error = max(abs(imposed - actual) for imposed, actual, _ in refs.values())
    station_errors = [key for key, report in result.get("stations", {}).items() if report["violated_limits"]]
    tol = 1e-12 * throughput
    report = result["report"]
    converged = (0 <= report["relative_mass_imbalance"] <= 1e-12
                 and all(0 <= report[k] <= 1e-8 for k in ("scaled_residual", "scaled_step")))
    check(throughput > 0. and max(worst, abs(net), service) <= tol
          and reference_error <= P_TOL and converged, "bilan, service ou convergence")
    check(not closure_errors, f"liaisons fermées ou à pression égale {closure_errors}")
    values = {}
    for key in REQUIRED_REGULATION:
        edge = links[key]
        setpoint = conditions["regulation"][key]["pressure_setpoint_pa_abs"]
        ports = p[edge.get("from")], p[edge.get("to")]
        mode = result["modes"][key]["mode"]
        check(mode == {"pressure": "regulating"} and q[key] > Q_TOL
              and abs(ports[1] - setpoint) <= P_TOL, f"régulation requise {key}")
        values[key] = dict(pressure_pa=ports, mass_kg_s=q[key])
    check(max(abs(q[key] - q["controlValve_110"]) for key in ("shortPipe_317", "controlValve_100")) <= Q_TOL,
          "débit des trois ouvrages du secteur 110")
    return dict(throughput_kg_s=throughput, worst_nodal_kg_s=worst, net_kg_s=net,
                service_gap_kg_s=service, maximum_exit_error_normal_m3_h=volume,
                references=refs, required_regulators=values, station_limits=station_errors,
                floating=result["floating"],
                pressure_range_pa=[min(p.values()), max(p.values())],
                pipe_momentum=pipe_residual(nodes, links, result, mesh_m=mesh_m))


def day_summary(day):
    if "initializer_refusal" in day:
        return {"initializer_refusal": day["initializer_refusal"], "completed": False,
                "pressure_mass_and_coverage": False}
    steps = day["steps"]
    previous = 0.
    pressure_violations = []
    hour_numbers = set()
    for step in steps:
        instant = step["t_s"]
        check(previous < instant <= previous + 300.0000001 and instant <= 86400.,
              "ordre ou taille des pas temporels")
        check(all(math.isfinite(step[field]) for field in ("linepack_kg", "cumulative_balance_kg",
                                                          "net_boundary_kg", "q_110_kg_s",
                                                          "step_balance_kg")),
              "champ temporel non fini")
        previous = instant
        number = round(instant / 3600.)
        if abs(instant - number * 3600.) <= 1e-6 and step["detailed"]:
            hour_numbers.add(number)
        if any(step[field] for field in ("high_nodes", "low_nodes", "high_pipes")):
            pressure_violations.append(instant)
    summary = dict(completed=False, elapsed_s=day["elapsed_s"], observed_steps=len(steps),
                   last_s=previous, hours=sorted(hour_numbers),
                   first_pressure_violation_s=min(pressure_violations, default=None),
                   steps_outside_pressure=len(pressure_violations),
                   worst_pressure_counts={field: max((step[field] for step in steps), default=0)
                                          for field in ("high_nodes", "low_nodes", "high_pipes")},
                   initial_mass_kg=day["initial_mass_kg"])
    if steps:
        last = steps[-1]
        rebuilt = [(math.fsum((step["linepack_kg"], -step["net_boundary_kg"], -day["initial_mass_kg"])),
                    step["t_s"]) for step in steps]
        worst_rebuilt = max(rebuilt, key=lambda row: abs(row[0]))
        summary.update(recomputed_max_balance_kg=abs(worst_rebuilt[0]),
                       recomputed_worst_balance_s=worst_rebuilt[1],
                       recomputed_final_balance_kg=rebuilt[-1][0],
                       recomputed_over_1e_7=sum(abs(error) > 1e-7 for error, _ in rebuilt),
                       stock_change_kg=last["linepack_kg"] - day["initial_mass_kg"],
                       final_balance_kg=last["cumulative_balance_kg"],
                       cumulative_boundary_kg=last["net_boundary_kg"],
                       maximum_step_balance_kg=max(abs(step["step_balance_kg"]) for step in steps),
                       range_110_kg_s=[min(step["q_110_kg_s"] for step in steps),
                                       max(step["q_110_kg_s"] for step in steps)])
    if "refusal" in day:
        summary["refusal"] = day["refusal"]
    else:
        report = day["report"]
        check(report["accepted"] == len(steps) and report["last_s"] == previous,
              "rapport et traces temporelles incohérents")
        summary.update(completed=previous == 86400. and hour_numbers == set(range(1, 25)),
                       rejected=report["rejected"], reductions=len(report["reductions"]),
                       stages=report["stages"])
    summary["c05_mass_and_coverage"] = summary["completed"] and abs(summary["final_balance_kg"]) <= 1e-7
    summary["pressure_mass_and_coverage"] = summary["c05_mass_and_coverage"] and not pressure_violations
    return summary


def evaluate(folder, document):
    nodes, links, nominal = corpus(folder)
    _, _, _, groups = load(folder)
    check(document["original_network"] == NETWORK_SHA, "empreinte du réseau importé")
    if "refusal" in document:
        return {"solver_refusal": document["refusal"]}
    result, conditions = (document[x] for x in ("result", "conditions"))
    edits = document["adjustments"]
    check((document["stamp"]["network_sha256"] != NETWORK_SHA) == bool(edits), "provenance des limites")
    service = hydraulic_service(nodes, links, nominal, result, conditions)
    points = list(bound_points(nodes, links, result, conditions, document["bounds_density_kg_m3"]))
    original = violations(points, [])
    adjusted = violations(points, edits)
    technical = [key for key, record in result["modes"].items()
                 if record["mode"] in ("out_of_law", "outside_technical_limits")]
    decisions = cdf_audit(groups, links, conditions, result)
    report = dict(service=service, cdf=decisions, original=original,
                  original_counts=Counter(item["path"] for item in original),
                  adjusted=adjusted, regulator_limits=technical,
                  accepted=not (adjusted or technical or service["station_limits"]))
    if "day" in document:
        report["day"] = day_summary(document["day"])
    return report


def edits_from(report):
    """Élargissement expérimental d'un palier au-delà de chaque observation."""
    edits = []
    for row in report["original"]:
        direction = row["direction"]
        increment = 1. if "mass_flow_bounds" in row["path"] else 100000.
        rounded = direction * (math.floor(direction * row["observed"] / increment) + 1) * increment
        edits.append({k: row[k] for k in ("object", "path", "before")} | {"after": rounded})
    return edits


def main():
    folder = Path(sys.argv[1])
    verdict = 0
    if len(sys.argv) == 2:
        report = strict_cuts(folder)
    else:
        options = sys.argv[3:]
        if options not in ([], ["--proposer-limites"], ["--verdict"]):
            raise ValueError("attendu : DAT [RÉSULTAT [--proposer-limites|--verdict]]")
        document = json.loads(Path(sys.argv[2]).read_text())
        report = evaluate(folder, document)
        if options == ["--proposer-limites"]:
            report = edits_from(report)
        if options == ["--verdict"]:
            if not report.get("accepted", False) or not report.get("day", {}).get("pressure_mass_and_coverage", True):
                verdict = 2
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))
    return verdict


if __name__ == "__main__":
    sys.exit(main())
