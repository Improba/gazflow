"""Contrôle des frontières et des résultats sans réutiliser les décisions du solveur."""
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from selection import FOLDER, HERE, SCN, check, corpus, kind
from read import FILES, value
from structural import load

BASE = HERE.parent / "echelle40"
sys.path.insert(0, str(BASE))
from audit import NETWORK_SHA, bound_points, cdf_audit, hydraulic_service, violations

HISTORICAL = json.loads((BASE / "resultats.json").read_text())["stationary"]
ADJUSTED = HISTORICAL["network_sha256_edited"]


def check_flows(nodes, flows, conditions, reference):
    sources = {i: q * value(nodes[i], "normDensity", "kg_per_m_cube")
               for i, q in flows.items() if kind(nodes[i]) == "source"}
    sinks = {i: -q for i, q in flows.items() if kind(nodes[i]) == "sink"}
    check(set(reference) == {"source_11"} and
          not set(reference).intersection(conditions["mass_injection_kg_s"]), "ancrage")
    actual_sources = {**reference, **conditions["mass_injection_kg_s"]}
    actual_sinks = {k: v["value"] for k, v in conditions["normal_volume_flow"].items()}
    for given, expected in ((actual_sources, sources), (actual_sinks, sinks)):
        check(given.keys() == expected.keys() and all(
            math.isclose(given[k], v, rel_tol=1e-13, abs_tol=1e-13) for k, v in expected.items()),
            "débit modifié ou manquant")
    return sources


def compare(doc, base, name, digest):
    check(doc["nomination"] == dict(path=str(FOLDER / name), sha256=digest), "nomination")
    check(doc["original_network"] == NETWORK_SHA and doc["stamp"]["network_sha256"] == ADJUSTED
          and doc["adjustments"] == json.loads((BASE / "bornes.json").read_text()), "réseau")
    for key in ("temperature_k", "bounds_density_kg_m3"):
        check(doc[key] == base[key], key)
    for key in ("solver_options", "model_options", "eos_evaluation"):
        check(doc["stamp"][key] == base["stamp"][key], key)
    for key in ("closed_elements", "pressure_pa_abs", "regulation", "stations"):
        check(doc["conditions"][key] == base["conditions"][key], key)


def evaluate(folder, out):
    nodes, links, nominal = corpus(folder)
    _, _, _, groups = load(folder)
    series = json.loads((HERE / "selection.json").read_text())
    base = json.loads((out / "2476.json").read_text())
    check(base["stamp"]["boundaries_sha256"] ==
          HISTORICAL["conditions_sha256"], "témoin")
    traces = [json.loads(line) for line in (out / "ramp.jsonl").read_text().splitlines()]
    results = {}
    for entry in [dict(name=Path(SCN).name, sha256=FILES[SCN]), *series["choices"]]:
        name, digest = entry["name"], entry["sha256"]
        raw = (folder / FOLDER / name).read_bytes()
        check(sha256(raw).hexdigest() == digest, "empreinte XML")
        scenario = ET.fromstring(raw).find("{*}scenario")
        flows = {e.get("id"): value(e, "flow", "1000m_cube_per_hour")/3.6
                 for e in scenario.findall("{*}node")}
        check(flows.keys() == nominal.keys(), "frontières")
        code = Path(name).stem[-4:]
        doc = json.loads((out / (code + ".json")).read_text())
        compare(doc, base, name, digest)
        conditions = doc["conditions"]
        sources = check_flows(nodes, flows, conditions, doc["nominated_reference_kg_s"])
        row = results[code] = dict(boundaries=doc["stamp"]["boundaries_sha256"],
                                   source_11_kg_s=sources["source_11"], accepted=False)
        if "refusal" in doc:
            check("result" not in doc, "refus avec résultats")
            err = doc["refusal"]
            check(err["model_stamp"] == doc["stamp"], "empreinte du refus")
            row["failure"] = dict(status=err["status"], control_valves=[
                k for k in err["objects"] if k.startswith("controlValve_")])
            trace, = [t for t in traces if t["code"] == code]
            row["continuation"] = trace["trace"]
            if trace["last"] != 1024:
                continue
            doc = json.loads((out / (code + "_last.json")).read_text())
            compare(doc, base, name, digest)
            check(doc["conditions"] == conditions and doc["stamp"]["boundaries_sha256"] ==
                  row["boundaries"], "frontières de fin de continuation")
        result = doc["result"]
        points = list(bound_points(nodes, links, result, conditions, doc["bounds_density_kg_m3"]))
        original = violations(points, [])
        adjusted = violations(points, doc["adjustments"])
        technical = [key for key, record in result["modes"].items()
                     if record["mode"] in ("out_of_law", "outside_technical_limits")]
        decisions = cdf_audit(groups, links, conditions, result)
        row.update(source_11_error_kg_s=result["injection"]["source_11"] - sources["source_11"],
                   original=Counter(v["path"] for v in original), technical=technical,
                   adjusted=adjusted, changed_groups=decisions["changed_groups"],
                   report=result["report"])
        row["tolerance_kg_s"] = 1e-12 * math.fsum(
            v for v in result["injection"].values() if v > 0)
        try:
            row["service"] = hydraulic_service(nodes, links, flows, result, conditions)
        except ValueError as exc:
            if str(exc) != "bilan, service ou convergence" or (
                    abs(row["source_11_error_kg_s"]) <= row["tolerance_kg_s"]):
                raise
            row["service_refusal"] = str(exc)
            row["exit_gap_normal_m3_h"] = max(abs(
                -result["injection"][k]/rho - flows[k]) * 3600
                for k, rho in result["density"].items())
            continue
        row["accepted"] = not (adjusted or technical or row["service"]["station_limits"])
    return results


if __name__ == "__main__":
    print(json.dumps(evaluate(*map(Path, sys.argv[1:])), indent=2, allow_nan=False, sort_keys=True))
