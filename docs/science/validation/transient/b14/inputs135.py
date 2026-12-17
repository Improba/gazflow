"""Reconstruct B14 withdrawals from the public 135-node nomination, independently of Rust."""
import hashlib
import json
import math
from pathlib import Path
import sys
import xml.etree.ElementTree as ET


def require(ok, message):
    if not ok:
        raise ValueError(message)


def public_flows(scenario):
    rates = {"entry": {}, "exit": {}}
    for node in scenario.findall("{*}node"):
        name, kind = node.get("id"), node.get("type")
        require(kind in rates and name and name not in rates[kind], "Identifiant ou type de nœud")
        flow, = node.findall("{*}flow")
        require(flow.get("unit") == "1000m_cube_per_hour" and flow.get("bound") == "both",
                f"{name}, unité ou borne")
        value = float(flow.attrib["value"])
        require(value == (660 if kind == "entry" else 40), f"{name}, volume normal horaire")
        rates[kind][name] = value * 1000 * .785 / 3600
    for kind, prefix, count in (("entry", "source", 6), ("exit", "sink", 99)):
        require(set(rates[kind]) == {f"{prefix}_{i}" for i in range(1, count+1)}, "Nœuds incomplets")
    require(math.isclose(math.fsum(rates["entry"].values()), math.fsum(rates["exit"].values()),
                         rel_tol=1e-14), "Nomination déséquilibrée")
    return rates["exit"]


def audit_demands(study, reference):
    variant = study["variant"]
    require(variant in ("nominal", "peak", "outage"), "Variante inconnue")
    initial = study["conditions"]["mass_injection_kg_s"]
    flows = study["boundary_profiles"]["mass_injection_kg_s"]
    require(flows.keys() == reference.keys(), "Périmètre des soutirages différent")
    # Integrate the supplied piecewise linear series, including its two endpoints.
    totals = [0.] * 25
    for name, rate in reference.items():
        profile = flows[name]
        points = profile["points"]
        require(profile["interpolation"] == "linear" and len(points) == 25, f"{name}, calendrier")
        require(type(initial.get(name)) in (float, int)
                and math.isclose(initial[name], -.4 * rate, abs_tol=1e-12, rel_tol=0),
                f"{name}, retrait initial")
        for h, point in enumerate(points):
            wave = math.sin(math.tau * h / 24)
            amplitude = .03 if variant == "peak" and wave > 0 else .01
            value = point["value"]
            require(type(point["time_s"]) in (int, float) and point["time_s"] == h * 3600
                    and type(value) in (float, int)
                    and math.isclose(value, -.4 * rate * (1 + amplitude * wave),
                                     rel_tol=0, abs_tol=1e-12), f"{name}, heure {h}")
            totals[h] -= value
    return {"variant": variant, "points": len(flows)*25, "maximum_kg_s": max(totals),
            "total_kg": math.fsum((a+b)*1800 for a, b in zip(totals, totals[1:]))}


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), "Clé répétée")
    return result


def audit(scn, bundle):
    case = Path(__file__).resolve().parents[2] / "stations/v4_gasmodels_gaslib135/case.json"
    expected = json.loads(case.read_bytes())["input"]["gaslib"]["source_sha256"]["GasLib-135.scn"]
    require(hashlib.sha256(scn).hexdigest() == expected, "Empreinte de la nomination")
    scenario, = ET.fromstring(scn).findall("{*}scenario")
    reference = public_flows(scenario)
    payload = json.loads(bundle, object_pairs_hook=unique)
    require(payload["schema_version"] in ("gazflow-active-day/v1", "gazflow-active-day/v2")
            and payload["duration_s"] == 86400, "Campagne ou durée inattendue")
    cases = [item for item in payload["studies"] if item["size"] == 135]
    require(sorted(case["variant"] for case in cases) == ["nominal", "outage", "peak"],
            "Variantes incomplètes")
    return {"file_sha256": hashlib.sha256(bundle).hexdigest(), "nomination_sha256": expected,
            "original_kg_s": math.fsum(reference.values()),
            "withdrawals": [audit_demands(item, reference) for item in cases]}


if __name__ == "__main__":
    print(json.dumps(audit(*(Path(s).read_bytes() for s in sys.argv[1:])), indent=2))
