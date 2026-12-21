"""Changer la pression de source_1 sur le seul témoin GasLib-135, puis vérifier les sorties."""
import json
from pathlib import Path
import subprocess
import sys
from mesurer_cli import CASES, read, require


def variant(directory, case, pressure):
    data = read(directory / "pressure_table" / f"{case}.json")
    request = data["request"]
    require(request["network_id"] == "GasLib-135" and request["duration_s"] == 86400
            and request["gerg_isothermal_table"] is True, "Cas inattendu")
    request["output_mode"] = "all_steps"
    request["initial"]["conditions"]["pressure_pa_abs"]["source_1"] = pressure
    for point in request["boundary_profiles"]["pressure_pa_abs"]["source_1"]["points"]:
        point["value"] = pressure
    return data


def run(engine, directory):
    for bar in (52, 53):
        for case in ("r001", "r10", "r1", "r5"):
            source = directory / f"{case}-{bar}.json"
            with source.open("x") as stream:
                json.dump(variant(directory, case, bar * 1e5), stream)
            with (directory / f"{case}-{bar}-out.json").open("xb") as stream:
                code = subprocess.run([engine, "run", source], stdout=stream, timeout=360).returncode
                require(code in (0, 3), "Erreur de lancement")


def review(directory, document, case, bar):
    source = variant(directory, case, bar * 1e5)
    require(source == read(directory / f"{case}-{bar}.json"), "Entrée modifiée")
    data = read(directory / f"{case}-{bar}-out.json")
    result = data["result"]
    require(source["network_sha256"] == data["network_sha256"] == document["network_sha256"]
            == result["model_stamp"]["network_sha256"], "Révision différente")
    network = document["network"]
    summary = result["summary"]
    rows = result["accepted_steps"]
    require(rows and len(rows) == result["accepted_step_count"] == summary["accepted_steps"]
            and result["output_mode"] == "all_steps", "Pas manquants")
    profiles = source["request"]["boundary_profiles"]["mass_injection_kg_s"]
    limits = summary["node_pressure_limits"]
    require(limits["coverage"]["complete"] == len(rows) and limits["bounded_nodes"] == 135,
            "Pression non couverte")
    worst, residual = float("inf"), 0
    for row in rows:
        t = row["time_s"]
        net = {n["id"]: 0. for n in network["nodes"]}
        for edge in network["edges"]:
            net[edge["from"]] += row["inlet_mass_flow_kg_s"][edge["id"]]
            net[edge["to"]] -= row["outlet_mass_flow_kg_s"][edge["id"]]
        for n in network["nodes"]:
            node = n["id"]
            p = row["pressure_pa_abs"][node]
            bounds = n["pressure_bounds_pa_abs"]
            worst = min(worst, p - bounds["min"], bounds["max"] - p)
            if node == "source_1":
                continue
            flow = 0.
            if node in profiles:
                profile = profiles[node]
                points = profile["points"]
                require(profile["interpolation"] == "linear"
                        and [s["time_s"] for s in points] == [0, 43200, 86400], "Profil inattendu")
                a, b = points[:2] if t <= 43200 else points[1:]
                flow = a["value"] + (b["value"] - a["value"]) * (t - a["time_s"]) / 43200
            residual = max(residual, abs(flow - net[node]))
    require(abs(worst - limits["minimum"]["margin_pa"]) < 1e-6, "Marge incohérente")
    return dict(case=case, bar_abs=bar, status=result["status"], reason=result.get("reason"),
                initial_equilibrium=result.get("initial_equilibrium", {}).get("is_equilibrium"),
                last_s=rows[-1]["time_s"], steps=len(rows), minimum_margin_pa=worst,
                max_node_balance_kg_s=residual, violated_steps=limits["violated_steps"],
                stock_change_kg=rows[-1]["linepack_kg"]-summary["initial"]["linepack_kg"]["min"]["value"],
                mass_residual_kg=summary["residual"]["signed_kg"])


if __name__ == "__main__":
    root = Path(sys.argv[1])
    if len(sys.argv) > 2:
        run(Path(sys.argv[2]).resolve(), root)
    doc = read(root / "net135.json")
    print(json.dumps([review(root, doc, c, b) for b in (52, 53) for c in CASES], indent=2, allow_nan=False))
