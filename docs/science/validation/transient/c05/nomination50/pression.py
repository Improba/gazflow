"""Étude de sensibilité après le refus du transfert, sans changer les bornes."""
from collections import Counter
from copy import deepcopy
from fractions import Fraction
import json
import math
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET

from audit50 import (BASE, FOLDER, HERE, bound_points, check, check_flows, compare, corpus,
                     hydraulic_service, value, violations)
from audit import day_summary

GRID = {"1590": [*range(-15000, -50001, -2500), -100000], "0685": [300000, 600000, 900000]}
PILOT = HERE.parent / "pilotage42/commandes.json"


def replay(out, binary, day=False):
    for code, offsets in GRID.items():
        seed = json.loads((out / (code + "_last.json")).read_text())["result"]
        seed_path = out / f"seed{code}.json"
        seed_path.write_text(json.dumps({k: seed[k] for k in ("p", "internal", "flow")}))
        for offset in offsets:
            selected = (code, offset) == ("1590", -15000)
            if day and not selected:
                continue
            commands = json.loads((BASE / "commandes.json").read_text())
            commands["references_pa"]["source_11"] += offset
            path = out / f"{code}_{offset}.json"
            path.write_text(json.dumps(commands))
            output = out / ("day.json" if day else "r" + path.name)
            args = [binary, "--nomination", f"nomination_hot_{code}.scn", path, seed_path,
                    output, BASE / "bornes.json"]
            subprocess.run(args + (["jour", PILOT] if day else []), check=True)


def summarize_day(day, commands=None):
    report = day_summary(day)
    check(day["actions"] == (json.loads(PILOT.read_text()) if commands is None else commands), "programme modifié")
    steps = day["steps"]
    if not steps:
        return report
    errors = []
    margins = []
    for s in steps:
        check(0 <= s["original_high_nodes"] - s["high_nodes"] <= 38, "plafonds")
        check(math.isfinite(s["q_1_kg_s"]), "régulateur")
        errors.append(Fraction(s["linepack_kg"]) - Fraction(day["initial_mass_kg"])
                      - Fraction(s["net_boundary_kg"]))
        margins.extend((m, k, obj, s["t_s"]) for m, k, obj in s["closest_pa"])
    check(float(errors[-1]) == report["recomputed_final_balance_kg"] and
          max(map(abs, map(float, errors))) == report["recomputed_max_balance_kg"],
          "comptabilité des stocks")
    report.update(schedule=day["schedule_sha256"], worst_node_margin_pa=min(margins),
                  original_high_nodes=[min(s["original_high_nodes"] for s in steps),
                                       max(s["original_high_nodes"] for s in steps)],
                  original_below_minimum_1=sum(s["q_1_kg_s"] < -1e-8 for s in steps),
                  study_below_minimum_1=sum(s["q_1_kg_s"] < -1.-1e-8 for s in steps),
                  hours_trace=[[s["t_s"]/3600, s["p_309_pa"], s["p_677_pa"],
                                s["linepack_kg"] - day["initial_mass_kg"]]
                               for s in steps if s["t_s"] % 3600 == 0])
    report["study_pass"] = (report["pressure_mass_and_coverage"] and
                            abs(errors[-1]) <= Fraction(1, 10_000_000)
                            and not report["study_below_minimum_1"])
    return report


def assess(folder, out, day=False):
    nodes, links, nominal = corpus(folder)
    inputs = json.loads((HERE / "selection.json").read_text())
    rows = []
    for code, offsets in GRID.items():
        base = json.loads((out / (code + "_last.json")).read_text())
        name = f"nomination_hot_{code}.scn"
        scn = ET.parse(folder / FOLDER / name).getroot().find("{*}scenario")
        flows = {e.get("id"): value(e, "flow", "1000m_cube_per_hour")/3.6
                 for e in scn.findall("{*}node")}
        check(flows.keys() == nominal.keys(), "frontières")
        digest, = [c["sha256"] for c in inputs["choices"] if c["name"] == name]
        for offset in offsets:
            expected = deepcopy(base)
            expected["conditions"]["pressure_pa_abs"]["source_11"] += offset
            doc = json.loads((out / f"r{code}_{offset}.json").read_text())
            compare(doc, expected, name, digest)
            conditions = doc["conditions"]
            check_flows(nodes, flows, conditions, doc["nominated_reference_kg_s"])
            check(conditions == expected["conditions"], "consigne ou débit modifié")
            row = dict(code=code, delta_pa=offset, accepted=False)
            rows.append(row)
            if "refusal" in doc:
                row["refusal"] = doc["refusal"]["reason"]
                continue
            r = doc["result"]
            service = hydraulic_service(nodes, links, flows, r, conditions)
            technical = [k for k, v in r["modes"].items()
                         if v["mode"] in ("out_of_law", "outside_technical_limits")]
            points = list(bound_points(nodes, links, r, conditions, doc["bounds_density_kg_m3"]))
            adjusted = violations(points, doc["adjustments"])
            row.update(accepted=not (adjusted or technical or service["station_limits"]),
                       adjusted=Counter(i["path"] for i in adjusted),
                       original=len(violations(points, [])),
                       technical=technical, stations=service["station_limits"],
                       service_gap_kg_s=service["service_gap_kg_s"],
                       p298_pa=r["p"]["sink_298"], p309_pa=r["p"]["sink_309"],
                       p677_pa=r["p"]["sink_677"])
            if day and (code, offset) == ("1590", -15000):
                check(row["accepted"], "départ refusé")
                actual = json.loads((out / "day.json").read_text())
                for key in ("conditions", "stamp", "adjustments", "nomination", "result"):
                    check(doc[key] == actual[key], "changement du départ")
                row["day"] = summarize_day(actual["day"])
    return rows


if __name__ == "__main__":
    operation, folder, out, *args = sys.argv[1:]
    if operation in ("grid", "day"):
        replay(Path(out), Path(args[0]), day=operation == "day")
    else:
        check(operation in ("check", "report"), "commande")
        print(json.dumps(assess(Path(folder), Path(out), day=operation == "report"),
                         sort_keys=True, indent=2, allow_nan=False))
