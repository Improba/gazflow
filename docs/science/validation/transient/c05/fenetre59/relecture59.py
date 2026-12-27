"""Relire les trajectoires 1590 en dehors du moteur."""
import importlib.util
import json
import math
from pathlib import Path
import sys

from indicateurs import HERE, differences, hourly, propagate, require

spec = importlib.util.spec_from_file_location("bank59", HERE.parent / "relaxation57/controler.py")
bank = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bank)
BASE = json.loads((HERE.parent / "convergence58/campagne.json").read_bytes())["cases"]["1590"]
WINDOWS = [(0, 7200), (61200, 68400), (82800, 86400)]
GRIDS = (75, 37.5, 18.75, 9.375)
SUFFIX = "c3572066a33938b95a10fa0ac3095933929d8551a7b9a654b939a2511ad5f190"


def check_windows(day, grid, local, spans=WINDOWS):
    windows = [dict(start_s=a, end_s=b, max_seconds=local) for a, b in spans] if local else []
    require(day["windows"] == windows, "plafonds")
    previous = 0
    for step in day["steps"]:
        t = step["t_s"]
        ceiling = grid
        for w in windows:
            a, b = w["start_s"], w["end_s"]
            require(not (previous < a < t or previous < b < t), "limite traversée")
            if a <= previous < b:
                ceiling = w["max_seconds"]
        require(0 < t - previous <= ceiling + 1e-8, "plafond non respecté")
        previous = t


def check_suffix(day, reference, flows, bounds):
    start = next(s for s in reference["steps"] if s["t_s"] == 61200)
    require(abs(day["initial_mass_kg"] - start["linepack_kg"]) < 1e-7, "masse à 17 h")
    require(day["report"]["accepted"] == len(day["steps"])
            and day["report"]["last_s"] == day["steps"][-1]["t_s"] == 10800, "tranche incomplète")
    maximum = 0.
    for s in day["steps"]:
        require(not any(s[k] for k in ("high_nodes", "low_nodes", "high_pipes",
                                       "original_high_nodes", "flow_violations_kg_s")), "limites")
        for field, (lo, hi) in flows.items():
            require(lo - 1e-8 <= s[field] <= hi + 1e-8, "débit")
        if "p" in s:
            require(bounds.keys() == s["p"].keys(), "nœuds")
            for n, (lo, hi) in bounds.items():
                require(lo - 1 <= s["p"][n] <= hi + 1, "pression")
        defect = s["linepack_kg"] - reference["initial_mass_kg"] - s["net_boundary_kg"]
        require(abs(defect) < 1e-7 and abs(s["step_balance_kg"]) < 1e-7, "bilan")
        maximum = max(maximum, abs(defect))
    return maximum


def at_probe(step):
    p = step["probe"]
    require(abs(p["p_out"] - step["pocket"]["p_1758_pa"]) < 1e-5, "pression aval")
    require(all(math.isfinite(p[k]) for k in ("q_out", "q_in", "p_in", "rho_out", "rho_in")),
            "sonde 2239")
    return {k: v for k, v in p.items() if k not in ("x_out", "x_in")} | {
        "composition_sha256": bank.fingerprint([p["x_in"], p["x_out"]])}


def campaign(archive, directory):
    actions = bank.inputs(archive, directory / "reference/s2/inputs", "1590")
    net = bank.prior.load(archive)
    bounds = {n: (bank.bar(e, "pressureMin"), bank.bar(e, "pressureMax")) for n, e in net[0].items()}
    checkpoint = bank.digest(directory / "etat17.json")
    rows, fields, origins = {}, {}, {}
    state = json.loads((directory / "etat17.json").read_bytes())
    for name, grid, local, start in [
        ("jour75", 75, None, 0),
        *((f"tranche{g}", g, None, 61200) for g in GRIDS),
        ("local75", 75, 18.75, 0), ("local37.5", 37.5, 9.375, 0),
        ("memoire75", 75, 18.75, 0), ("memoire37.5", 37.5, 9.375, 0),
        ("uniforme18.75", 18.75, None, 0), ("uniforme9.375", 9.375, None, 0),
        *((f"{option}{g}", g, None, 0) for option in ("classes", "temoin", "milieu", "fines")
          for g in (75, 37.5))
    ]:
        path = directory / (name + ".json")
        doc = json.loads(path.read_bytes())
        require("day" in doc, f"journée absente ou calcul en cours : {name}")
        day = doc["day"]
        if name.startswith("classes") and "refusal" in day:
            bank.configuration(doc, "1590", "thermal_relaxation", grid)
            require(day["parcel_reduction"] == dict(width=0.0001, limit=8192)
                    and day["actions"] == actions and not day["windows"]
                    and "report" not in day and day["steps"][-1]["t_s"] < 86400,
                    "refus de fusion")
            rows[name] = dict(sha256=bank.digest(path), elapsed_s=day["elapsed_s"],
                              last_s=day["steps"][-1]["t_s"], accepted=len(day["steps"]),
                              refusal=day["refusal"]["reason"])
            continue
        require("report" in day and "refusal" not in day and day["actions"] == actions
                and day["restart_s"] == start, name)
        spans = [(0, 7200), (43200, 86400)] if name.startswith("memoire") else WINDOWS
        check_windows(day, grid, local, spans)
        flows = bank.monitor_flows(net[1], doc["bounds_density_kg_m3"])
        fields[name] = hourly(day, 3 if start else 24)
        if name == "jour75":
            reference = day
            start_doc = doc
            saved = next(s for s in day["steps"] if s["t_s"] == 61200)
            require(state["pressure_pa_abs"] == saved["p"]
                    and state["cumulative_boundary_mass_kg"] == saved["net_boundary_kg"]
                    and state["cumulative_balance_error_kg"] == saved["cumulative_balance_kg"],
                    "état enregistré à 17 h")
        if start:
            require(day["schedule_sha256"] == SUFFIX
                    and day["origin_sha256"] == checkpoint, "reprise")
            require(all(doc[k] == start_doc[k] for k in (
                "adjustments", "nomination", "conditions", "bounds_density_kg_m3",
                "temperature_k", "nominated_reference_kg_s", "result", "stamp")),
                "modification du cas de départ")
            solver = reference["solver"]
            require(day["solver"] == dict(solver, step_control=dict(
                solver["step_control"], max_seconds=grid)) and "shooting" not in day, "solveur")
            balance = check_suffix(day, reference, flows, bounds)
        else:
            if name.startswith(("classes", "fines")):
                width, capacity = 0.0001, 8192
            elif name.startswith("milieu"):
                width, capacity = 0.001, 8192
            else:
                width, capacity = 0.01, 1024
            if name.startswith(("classes", "temoin", "milieu", "fines")):
                require(day["parcel_reduction"] == dict(width=width, limit=capacity),
                        "classes de composition")
            require((day.get("sensitivity") == "source") == name.startswith(("temoin", "milieu", "fines")),
                    "sensibilité de couplage")
            # La politique de fusion est incluse dans l'état initial sérialisé.
            origin = origins.setdefault(width, day["origin_sha256"])
            require(day["origin_sha256"] == origin, "origine")
            initial = bank.fingerprint([doc[k] for k in ("conditions", "result", "bounds_density_kg_m3",
                                                          "temperature_k", "nominated_reference_kg_s")]
                                       + [day["initial_mass_kg"]])
            require(initial == BASE["initial_sha256"], "permanent")
            stationary = bank.prior.stationary(archive, net, "1590", doc)
            require(stationary["technical_pass"] and stationary["limits_checked"] == 23284, "stationnaire")
            report, _ = bank.analyze(doc, "1590", "thermal_relaxation", grid, bounds, flows,
                                     actions, True, parcel_capacity=capacity)
            require(report["gates"]["limits_and_mass"], "limites et bilan")
            balance = report["recomputed_max_balance_kg"]
        probes = [s for s in day["steps"] if 61200 < start + s["t_s"] <= 72000]
        for s in probes:
            at_probe(s)
        rows[name] = dict(sha256=bank.digest(path), elapsed_s=day["elapsed_s"], **day["report"],
                          peak_rss_kib=day["peak_rss_kib"],
                          max_parcels=max(s["max_parcels"] for s in day["steps"]),
                          total_parcels_peak=max(s["total_parcels"] for s in day["steps"]),
                          max_balance_kg=balance, windows=day["windows"],
                          stock_change_kg=day["steps"][-1]["linepack_kg"] - day["initial_mass_kg"],
                          at_19h=at_probe(next(s for s in probes if s["t_s"] + start == 68400)))
        if name.startswith(("temoin", "milieu", "fines")):
            rows[name]["branch"] = {
                int(s["t_s"]): {k: v["parcels"] for k, v in s["branch"].items()}
                for s in day["steps"] if s["t_s"] in (61200, 64800, 68400, 86400)}
    gaps = {f"{a}/{b}": differences(fields[f"tranche{a}"], fields[f"tranche{b}"])
            for a, b in zip(GRIDS, GRIDS[1:])}
    gaps["jour"] = differences(fields["local75"], fields["local37.5"])
    gaps["memoire"] = differences(fields["memoire75"], fields["memoire37.5"])
    gaps["uniforme"] = differences(fields["uniforme18.75"], fields["uniforme9.375"])
    for option in ("classes", "temoin", "milieu", "fines"):
        if option + "75" in fields and option + "37.5" in fields:
            gaps[option] = differences(fields[option + "75"], fields[option + "37.5"])
    initial, marked = (json.loads((directory / f"ind_{key}.json").read_bytes())
                       for key in ("jour", "memoire"))
    require(propagate(initial, gaps["jour"], 6, 5.) == marked, "fenêtres de mémoire")
    old = {t - 61200: p for t, p in fields["jour75"].items() if 61200 < t <= 72000}
    gaps["restart"] = differences(old, fields["tranche75"])
    width_effect = {}
    for step in ("75", "37.5"):
        for a, b in (("temoin", "milieu"), ("milieu", "fines"), ("temoin", "fines")):
            row = max(differences(fields[a + step], fields[b + step]), key=lambda v: v["gap_pa"])
            width_effect[f"{step}/{a}/{b}"] = row
    return dict(checkpoint_sha256=checkpoint, suffix_schedule_sha256=SUFFIX,
                width_effect=width_effect,
                origins_by_width=origins, runs=rows, hourly=gaps,
                under_5_pa={key: all(row["gap_pa"] < 5 for row in gaps[key]) if key in gaps else None
                            for key in ("jour", "memoire", "uniforme", "classes", "temoin", "milieu", "fines")})


if __name__ == "__main__":
    result = campaign(Path(sys.argv[1]), Path(sys.argv[2]))
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if result["under_5_pa"]["fines"] else 1)
