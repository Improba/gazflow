"""Contrôle hors navigateur des deux témoins synthétiques C10 sur 49 heures."""
import argparse
from datetime import datetime, timedelta
from decimal import Decimal as D
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "comptage-e04"))
import comptage

NODE = "aval-c10"
START = datetime.fromisoformat("2025-10-25T04:00:00+00:00")
HOUR = 3600000
BASIS = dict(metering_pressure_pa_abs=101325, metering_temperature="c15",
             combustion_temperature="c0")
HALF = D("0.5")
HIGH = D("0.7")


def utc(i):
    return (START + timedelta(hours=i)).strftime("%Y-%m-%dT%H:%M:%SZ")


def require(ok, label):
    if not ok:
        raise ValueError(label)


def near(value, expected, label, absolute=None):
    require(type(value) in (D, int), label)
    tol = D(absolute) if absolute else D("1e-8") * max(1, abs(expected))
    require(abs(value - expected) <= tol, f"{label} ({value} au lieu de {expected})")


def executions(data):
    plan = data["dossier"]["plan"]
    runs = data["dossier"]["executions"]
    histories = data["histories"]
    require(plan["day"] == dict(date="2025-10-25", cutoff="06:00", zone="Europe/Paris"),
            "journée gazière")
    require(len(runs) == len(histories) == 3 and len(plan["variants"]) == 2, "trois parcours")
    require(len({r["id"] for r in runs}) == 3, "identifiants distincts")
    for j, (run, history) in enumerate(zip(runs, histories)):
        request, outcome = run["request"], run["outcome"]
        require(run["state"] == "completed" and run["id"] == run["report"]["run_id"]
                and outcome["status"] == "converged" and outcome["complete"] is True
                and outcome["coveredSeconds"] == 176400, "calcul incomplet")
        require(run.get("variantId") == (plan["variants"][j-1]["id"] if j else None),
                "ordre des variantes")
        require(request["calendar_origin"]["start_utc"] == utc(0), "origine UTC")
        require([s["time_s"] for s in history] == list(range(3600, 176401, 3600)),
                "chronologie de sortie")
        near(history[-1]["linepack_kg"], outcome["finalStock"], "stock final")
        yield request, run["report"], history


def check_plan(data):
    plan = data["dossier"]["plan"]
    first, second = plan["nominations"]
    change = plan["variants"][0]["nomination"]
    for entry, name, start, end, issue in ((first, "J-v1", 0, 25, 0),
                                           (second, "J1-v1", 25, 49, 0),
                                           (change, "J1-v2", 25, 49, 25)):
        require((entry["id"], entry["from_utc"], entry["until_utc"], entry["issued_at_utc"])
                == (name, utc(start), utc(end), utc(issue)), "validité de la nomination")
    require(NODE not in first["mass_profiles_kg_s"], "J doit utiliser la prévision")
    for nomination, flow in ((second, HALF), (change, HIGH)):
        require(nomination["mass_profiles_kg_s"][NODE] == [dict(time_s=0, value=-flow)],
                "soutirage nommé")
    forecast = plan["forecast"]
    node = forecast["nodes"][NODE]
    require(forecast["issued_at_utc"] == utc(0) and node["allocation_fraction"] == D("0.25")
            and node["pcs_0c_mj_per_kg"] == 50 and len(node["slots"]) == 49, "prévision J")
    baseline = []
    for i, slot in enumerate(node["slots"]):
        require(slot["start_utc"] == utc(i) and slot["last_input_receipt_utc"] == utc(0),
                "chronologie de prévision")
        mwh = slot["prediction_mwh_pcs_0c"]
        require(mwh == (0 if i == 0 else 100 if i < 25 else 120), "prévision témoin")
        if i < 25:
            flow = mwh * node["allocation_fraction"] / node["pcs_0c_mj_per_kg"]
            baseline.append(dict(time_s=i * 3600, value=-flow))
    for j, (request, _, history) in enumerate(executions(data)):
        after = HIGH if j == 1 else HALF
        points = request["boundary_profiles"]["mass_injection_kg_s"][NODE]["points"]
        require(points == baseline + [dict(time_s=90000, value=-after)], "priorité des nominations")
        require(history[:25] == data["histories"][0][:25], "passé modifié")
        for i, state in enumerate(history):
            expected = 0 if i == 0 else HALF if i < 25 else after
            near(state["outlet_mass_flow_kg_s"]["tube-c10"] * 3600,
                 expected * 3600, f"débit de fin de pas {i+1}", "1e-5")
    return dict(common_states=25, hours=[25, 24], checked_flow_samples=147)


def measure(value, source):
    return dict(value=value, absolute_bound=None, source=source, quality="good")


def deliveries(history):
    """Le PCS vient du nœud. Seul le volume est lu dans le cumul de livraison."""
    start = int(START.timestamp()) * 1000
    grid = dict(start_utc_ms=start, end_utc_ms=start + 49 * HOUR, step_ms=HOUR)
    basis = dict(BASIS, gas_basis="dry", calorific="gross")
    sources = {key: dict(kind="synthetic", reference=ref, method_version="C10/v1")
               for key, ref in [("vol", "C04 volume aval"), ("pcs", "PCS au nœud aval")]}
    intervals = []
    previous_volume = previous_energy = previous_mass = 0
    for i, state in enumerate(history):
        q = state["quality"]
        audit = q["delivery_audit_cumulative"]
        require(audit["basis"] == BASIS and audit["duration_s"] == state["time_s"],
                "base ou durée du cumul")
        row = audit["deliveries"][NODE]
        props = q["node_properties"][NODE]
        require(props["composition"] == [1] + [0]*20, "méthane pur")
        volume = row["reference_volume_m3"] - previous_volume
        mass = row["mass_kg"] - previous_mass
        energy = row["gross_energy_j"] - previous_energy
        near(mass, 1800, "masse livrée par heure", "1e-5")
        near(energy, mass * props["pcs_j_kg"], "énergie massique par heure")
        near(energy, volume * props["pcs_j_m3"], "énergie volumique par heure")
        intervals.append(dict(start_utc_ms=start+i*HOUR, end_utc_ms=start+(i+1)*HOUR,
                              volume_basis={k: basis[k] for k in comptage.METER_BASE},
                              pcs_basis=basis, observations={
                                  "reference_volume_m3": measure(volume, "vol"),
                                  "pcs_kwh_m3": measure(D(props["pcs_j_m3"]) / 3600000, "pcs")}))
        previous_volume, previous_mass = row["reference_volume_m3"], row["mass_kg"]
        previous_energy = row["gross_energy_j"]
    near(previous_mass, 88200, "masse livrée totale", "1e-5")
    archive = dict(schema_version=comptage.METHOD, scope=NODE, basis=basis, grid=grid,
                   sources=sources, intervals=intervals)
    ref = dict(schema_version="gazflow-comptage-c04-reference/v1", source="C10 cumul C04",
               scope=NODE, gas_basis="dry", audit=audit, start_utc_ms=start,
               end_utc_ms=grid["end_utc_ms"])
    compared = comptage.compare_c04(comptage.reconstruct(archive), ref)
    require(compared["status"] == "compared", "rapprochement impossible")
    near(D(compared["energy_delta_kwh"]) + D(compared["c04_energy_kwh"]),
         D(compared["c04_energy_kwh"]), "écart E04")
    # 01 h UTC, seconde occurrence de 02 h en Europe/Paris le 26 octobre.
    del intervals[21]
    gap = comptage.compare_c04(comptage.reconstruct(archive), ref)
    require(gap["status"] == "incompatible" and gap["reasons"] == ["incomplete_reconstruction"],
            "heure manquante non détectée")
    return dict(energy_kwh=compared["c04_energy_kwh"], delta_kwh=compared["energy_delta_kwh"],
                gap=gap["reasons"][0])


def check_charges(data):
    results, totals = [], []
    for j, (request, report, history) in enumerate(executions(data)):
        results.append(deliveries(history))
        stock = report["summary"]["initial"]["linepack_kg"]["min"]["value"]
        near(stock, data["histories"][0][-1]["linepack_kg"], "stock comparable")
        for step, base in zip(history, data["histories"][0]):
            near(step["linepack_kg"], stock, "variation du stock")
            for key in ("mass_kg", "gross_energy_j"):
                def value(s):
                    return s["quality"]["delivery_audit_cumulative"]["deliveries"][NODE][key]
                near(value(step), value(base), f"comparabilité {key}")
        if j == 2:
            require(request.get("transport_cost") is None and report.get("transport_cost") is None,
                    "charges manquantes chiffrées")
            continue
        charge = D("1.1") if not j else D("4.1")
        rule = request["transport_cost"]
        require(rule["operating_cost_eur"] == charge and rule["electricity_energy_j"] == 0
                and rule["opening_stock_eur_per_kg"] == D("0.4")
                and rule["purchase_eur_per_kg"] == {"amont-c10": HALF}, "tarifs du témoin")
        cost = report["transport_cost"]["report"]
        for key in ("opening_stock", "closing_stock"):
            near(cost[key]["mass_kg"], stock, key)
        near(cost["deliveries"][NODE]["mass_kg"], 88200, "masse valorisée", "1e-5")
        near(cost["deliveries"][NODE]["gross_energy_j"], D(results[j]["energy_kwh"]) * 3600000,
             "énergie valorisée")
        expected = stock * D("0.4") + 88200 * HALF + charge
        for key in ("total_input_eur", "total_allocated_eur"):
            near(cost[key], expected, key, "1e-6")
        totals.append(cost["total_input_eur"])
    near(totals[1] - totals[0], 3, "différence de charges", "1e-6")
    return dict(counting=results, totals_eur=totals + [None], delivered_kg=88200)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    folder = parser.parse_args().folder
    result = {}
    for name, check in (("plan", check_plan), ("charges", check_charges)):
        raw = (folder / (name + ".json")).read_bytes()
        result[name] = dict(sha256=sha256(raw).hexdigest(), **check(comptage.load(raw)))
    print(json.dumps(result, indent=2, default=str))


if __name__ == "__main__":
    main()
