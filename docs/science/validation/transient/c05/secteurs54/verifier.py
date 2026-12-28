"""Audit R08 sans changement de bornes. Relecture des entrées GasLib et des résultats SI."""
from collections import Counter
import json
import math
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from preparer import FOLDER, HERE, check, read, sha256
from audit50 import (NETWORK_SHA, bound_points, cdf_audit, check_flows, hydraulic_service,
                     load, value, violations)
from pression import summarize_day


def stationary(folder, network, code, doc, *, mesh_m=2000):
    nodes, links, _, groups = network
    name = f"nomination_hot_{code}.scn"
    data = (folder / FOLDER / name).read_bytes()
    check(doc["adjustments"] == [] and doc["original_network"] == NETWORK_SHA
          and doc["stamp"]["network_sha256"] == NETWORK_SHA, "modification du réseau")
    check(doc["nomination"] == dict(path=str(FOLDER / name), sha256=sha256(data).hexdigest()),
          "mauvaise nomination")
    check("refusal" not in doc and "result" in doc, "échec de la résolution")
    xml = ET.fromstring(data).find("{*}scenario")
    flows = {e.get("id"): value(e, "flow", "1000m_cube_per_hour")/3.6
             for e in xml.findall("{*}node")}
    r, c = doc["result"], doc["conditions"]
    check_flows(nodes, flows, c, doc["nominated_reference_kg_s"])
    service = hydraulic_service(nodes, links, flows, r, c, mesh_m=mesh_m)
    points = list(bound_points(nodes, links, r, c, doc["bounds_density_kg_m3"], mesh_m=mesh_m))
    bad = violations(points, [])
    decisions = cdf_audit(groups, links, c, r)
    technical = [k for k, v in r["modes"].items()
                 if v["mode"] in ("out_of_law", "outside_technical_limits")]
    regs = {}
    for number in [1, 2, 13, 61, 80, 81, 82, 86, 91]:
        k = f"controlValve_{number}"
        a, b = [r["p"][links[k].get(side)] for side in ("from", "to")]
        regs[k] = dict(inlet_pa=a, outlet_pa=b, flow_kg_s=r["flow"][k], mode=r["modes"][k]["mode"])
    return dict(boundaries=doc["stamp"]["boundaries_sha256"], limits_checked=len(points),
                violations=bad, service=service, regulator_modes_outside_limits=technical,
                technical_pass=not (bad or technical or service["station_limits"]),
                cdf_affected_groups=decisions["changed_groups"],
                cdf_departures=len(decisions["departures"]), absent=decisions["absent"],
                regulators=regs)


def day_report(doc, initial, commands):
    for key in ["stamp", "conditions", "adjustments", "nomination", "result"]:
        check(doc[key] == initial[key], f"départ modifié ({key})")
    day = doc["day"]
    check(day["solver"]["relative_tolerance"] == 2e-13
          and day["solver"]["continuity_tolerance"] == 1e-14, "précision")
    report = summarize_day(day, commands)
    events = Counter()
    worst = {}
    for step in day["steps"]:
        check(step["original_high_nodes"] == step["high_nodes"], "bornes d’origine")
        check(isinstance(step["flow_violations_kg_s"], list), "débits non vérifiés")
        for key, flow in step["flow_violations_kg_s"]:
            check(math.isfinite(flow), "débit non fini")
            events[key] += 1
            if key not in worst or abs(flow) > abs(worst[key][0]):
                worst[key] = [flow, step["t_s"]]
    report["flow_excursions"] = dict(events)
    report["largest_flagged_flows_kg_s_and_time_s"] = worst
    report["flow_86_range_kg_s"] = [
        f(s["controlValve_86"] for s in day["steps"]) for f in (min, max)
    ]
    report["all_steps_pass"] = report.pop("study_pass") and not events
    report["inventory_within_1kg"] = report["completed"] and abs(report["stock_change_kg"]) < 1.
    return report


def compare(folder, out, codes):
    network = load(folder)
    answers = {}
    for code in codes:
        base, adjusted = [read(out / f"{name}{code}-res.json") for name in ("avant", "z")]
        before, after = [stationary(folder, network, code, doc) for doc in (base, adjusted)]
        check(len(before["violations"]) == 39 and after["technical_pass"], "bornes")
        for k in ("pressure_pa_abs", "mass_injection_kg_s", "normal_volume_flow"):
            check(base["conditions"][k] == adjusted["conditions"][k], "frontières modifiées")
        answers[code] = {"initial": before, "sectors": after}
    return answers


if __name__ == "__main__":
    folder, out = map(Path, sys.argv[1:])
    print(json.dumps(compare(folder, out, ("2476", "1590")), indent=2,
                     sort_keys=True, allow_nan=False))
