"""Generate hourly offline requests using the hydraulic forcing of D14 GasLib-135."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET

RAMPS = {"r001": 1.0001, "r1": 1.01, "r5": 1.05, "r10": 1.10}
DURATION = 86400
HOURS = list(range(3600, DURATION + 1, 3600))


def require(test, reason):
    if not test:
        raise ValueError(reason)


def read(path):
    return json.loads(path.read_text())


def digest(data):
    return sha256(data).hexdigest()


def conditions(scn, record, catalogue):
    raw = scn.read_bytes()
    require(digest(raw) == record["input_hashes"]["GasLib-135.scn"], "Nomination GasLib inattendue")
    scenario = ET.fromstring(raw).find("{*}scenario")
    require(scenario.get("id") == record["nomination"] == "nomination_1", "Nomination inattendue")
    stations = dict(sorted(record["station_commands"].items()))
    anchors = record["pressure_boundaries"]
    require(anchors == {"source_1": 6_000_000.0} and not any(record[k] for k in (
        "bypass_directions", "closed_elements", "regulation_commands")),
        "Le périmètre hydraulique D14 a changé")
    net = catalogue["network"]
    require(len(net["nodes"]) == 135 and len(net["edges"]) == 170
            and {e["id"] for e in net["edges"] if e["kind"] == "compressor_station"} == stations.keys()
            and len(stations) == 29 and all(v == {"command": "forced_bypass"} for v in stations.values()),
            "Stations du catalogue différentes du banc")
    rates = {}
    anchor_count = 0
    rho = record["reference_density_kg_m3"]
    nodes = {n["id"]: n["kind"] for n in net["nodes"]}
    for node in scenario.findall("{*}node"):
        name = node.attrib["id"]
        direction = node.attrib["type"]
        require(direction in ("entry", "exit") and nodes.get(name) == direction, f"Frontière inconnue {name}")
        if name in anchors:
            anchor_count += 1
            continue
        flow, = node.findall("{*}flow")
        require(name not in rates and flow.attrib["unit"] == "1000m_cube_per_hour"
                and flow.attrib["bound"] == "both", f"Débit inattendu {name}")
        normal_volume_s = float(flow.attrib["value"]) / 3.6
        sign = 1 if direction == "entry" else -1
        rates[name] = sign * (normal_volume_s * rho)
    require(anchor_count == 1 and len(rates) == record["mass_boundaries"] == 104,
            "Nombre de frontières massiques inattendu")
    values = dict(stations=stations, pressure_pa_abs=anchors, mass_injection_kg_s=dict(sorted(rates.items())))
    raw = json.dumps(values, separators=(",", ":"), ensure_ascii=False, allow_nan=False).encode("utf-8")
    require(digest(raw) == record["conditions_hash"], "Les conditions ne retrouvent pas l’empreinte D14")
    return values, digest(raw)


def linear(initial, peak):
    return dict(interpolation="linear", points=[
        {"time_s": 0, "value": initial},
        {"time_s": DURATION // 2, "value": peak},
        {"time_s": DURATION, "value": initial},
    ])


def make(network_sha, base, factor, output_mode):
    return {
        "schema_version": "gazflow-calculation/v1",
        "network_sha256": network_sha,
        "kind": "transient",
        "request": {
            "network_id": "GasLib-135",
            "delivery": "batch",
            "duration_s": DURATION,
            "output_mode": output_mode,
            "output_times_s": HOURS,
            "model_options": {
                "eos": "gerg2008",
                "friction": "colebrook_white",
                "convective_term": False,
                "thermal": False,
                "quality": False,
                "reference_conditions": {"temperature_k": 273.15, "pressure_pa": 101325.0},
            },
            "solver_options": {
                "relative_tolerance": 1e-8,
                "continuity_tolerance": 1e-12,
                "ncp_switch_residual": 1e-4,
                "max_iterations": 80,
                "integrator": "tr_bdf2",
                "step_control": dict(adaptive=True, min_seconds=15, max_seconds=1800, max_step_ratio=2,
                                     relative_tolerance=1e-4, absolute_density_kg_m3=1e-6,
                                     absolute_flow_kg_s=1e-6, absolute_temperature_k=1e-3,
                                     error_estimator="step_doubling"),
            },
            "closure": {
                "temperature_k": 288.15,
                "max_cell_length_m": 2000,
                "mole_fractions": {"CH4": 1.0},
                "eos": {"model": "gerg2008"},
            },
            "initial": {"method": "steady", "conditions": base},
            "boundary_profiles": {
                "pressure_pa_abs": {n: linear(p, p) for n, p in base["pressure_pa_abs"].items()},
                "mass_injection_kg_s": {
                    n: linear(q, factor * q if q < 0 else q)
                    for n, q in base["mass_injection_kg_s"].items()
                },
            },
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scn", type=Path)
    parser.add_argument("d14_record", type=Path)
    parser.add_argument("catalogue", type=Path, help="response to GET /api/v2/networks/GasLib-135")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--output-mode", choices=("requested", "all_steps"), default="requested")
    args = parser.parse_args()
    catalogue, record = read(args.catalogue), read(args.d14_record)
    require(catalogue["network_id"] == record["dataset"] == "GasLib-135"
            and record["study"] == "transient" and record["scenario"] == "published_flows"
            and re.fullmatch(r"[a-f0-9]{64}", catalogue["network_sha256"]),
            "Catalogue ou enregistrement D14 inattendu")
    base, fingerprint = conditions(args.scn, record, catalogue)
    args.out.mkdir(parents=True, exist_ok=True)
    for ramp, factor in RAMPS.items():
        name = args.out / f"gaslib135-{ramp}-1800-15.json"
        payload = make(catalogue["network_sha256"], base, factor, args.output_mode)
        with name.open("x") as stream:
            json.dump(payload, stream, indent=2, allow_nan=False)
            stream.write("\n")
        print(name)
    print(f"Conditions initiales D14 SHA-256 {fingerprint}")


if __name__ == "__main__":
    main()
