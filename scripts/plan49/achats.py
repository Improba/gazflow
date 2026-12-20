#!/usr/bin/env python3
"""Chiffrer les achats GasLib-40 sur 49 h avec un barème explicitement synthétique."""

import argparse
from datetime import datetime, timedelta
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys

from verifier import (B14_V1, CUT, END, FLOW_KG_S, HOUR, HOURS, MASS_KG, NETWORK, STEP,
                      b14_reference, civil_calendar, finite, load_json, read_record, require, verify)


SOURCES = ("source_1", "source_2", "source_3")
METHODS = ("left", "right", "trapezoid")
STEPS = END // STEP
PER_HOUR = HOUR // STEP
LIMIT_KG = 1.0
TARIFF = "gazflow-plan49-synthetic-prices/v1"


def check_tariff(tariff):
    require(tariff.keys() == {"schema_version", "network_sha256", "source", "periods"}
            and tariff["schema_version"] == TARIFF and tariff["network_sha256"] == NETWORK
            and isinstance(tariff["source"], str) and tariff["source"].strip(),
            "Version, réseau ou origine du barème synthétique incompatible")
    calendar = civil_calendar()
    dates = [calendar[key] for key in ("start_utc", "j1_utc", "end_utc")]
    require(len(tariff["periods"]) == 2, "Deux journées tarifaires requises")
    for day, period in enumerate(tariff["periods"]):
        require(period.keys() == {"start_utc", "end_utc", "eur_per_kg", "operating_eur", "electricity_eur_per_mwh"}
                and [period["start_utc"], period["end_utc"]] == dates[day:day + 2],
                "Période ou postes du barème incompatibles")
        prices = period["eur_per_kg"]
        require(prices.keys() == set(SOURCES)
                and all(finite(p) and p >= 0 for p in (*prices.values(), period["operating_eur"],
                                                      period["electricity_eur_per_mwh"])),
                "Prix ou charges manquants, négatifs ou invalides")


def check_model(run, model):
    stamp = run["stamp"]
    require(stamp["model_options"] == model["model_options"]
            and stamp["solver_options"] == model["solver_options"]
            and stamp["eos_evaluation"] == "direct", "Modèle différent du témoin B14")
    balance = run["balance"]
    margins = balance["stations"]["compressorStation_4"]["margins"]
    require(margins and all(m["observed_steps"] == STEPS and m["violated_steps"] == 0
                            and finite(m["min_si"]) for m in margins),
            "Limites de la station non vérifiées sur les 588 pas")
    residual = balance["residual"]
    require(residual["coverage"]["complete"] == STEPS and finite(residual["signed_kg"])
            and abs(residual["signed_kg"] - run["residual_kg"]) <= 1e-12,
            "Bilan hydraulique incomplet ou modifié")


def check_samples(inputs, opening, run):
    samples = run["supply_samples"]
    require(len(samples) == STEPS + 1, "Historique des achats incomplet")
    imposed = inputs["imposed_injection_kg_s"]
    require(imposed.keys() == set(SOURCES[1:]), "Origine des injections imposées incompatible")
    for i, sample in enumerate(samples):
        t = i * STEP
        injection = sample["injection_kg_s"]
        require(finite(sample["time_s"]) and sample["time_s"] == t
                and finite(sample["anchor_pa_abs"])
                and abs(sample["anchor_pa_abs"] - inputs["anchor"]["pa_abs"]) <= 1,
                f"Grille ou pression de l’ancre incorrecte à {t} s")
        require(injection.keys() == set(SOURCES) and all(finite(q) and q >= 0 for q in injection.values())
                and all(abs(injection[node] - q) <= FLOW_KG_S for node, q in imposed.items()),
                f"Injection absente, inversée ou incompatible à {t} s")
        require(finite(sample["pipe_1_inlet_kg_s"])
                and abs(injection["source_1"] - sample["pipe_1_inlet_kg_s"]) <= FLOW_KG_S,
                f"Débit de l’ancre différent de celui de pipe_1 à {t} s")
        inlet, outlet = sample["cs4_inlet_kg_s"], sample["cs4_outlet_kg_s"]
        fuel = run["fuel_samples_s_kg_s"][i][1]
        power = sample["cs4_electrical_input_w"]
        require(finite(inlet) and finite(outlet) and outlet > 0 and finite(power) and power == 0
                and abs(injection["source_3"] - inlet) <= FLOW_KG_S
                and abs(inlet - outlet - fuel) <= FLOW_KG_S,
                f"Prélèvement combustible ou entraînement de CS4 incohérent à {t} s")
        stock, net = sample["linepack_kg"], sample["boundary_kg"]
        require(finite(stock) and stock > 0 and finite(net)
                and abs(stock - opening - net) <= 1e-7 + 1e-10 * opening,
                f"Stock ou bilan de frontière incohérent à {t} s")
    require(samples[0]["linepack_kg"] == opening and samples[0]["boundary_kg"] == 0
            and abs(samples[-1]["linepack_kg"] - run["final_kg"]) <= 1e-10 * opening
            and samples[-1]["boundary_kg"] == run["boundary_kg"], "Stocks de départ et de clôture incompatibles")


def integrals(rates):
    left = STEP * fsum(rates[:-1])
    right = STEP * fsum(rates[1:])
    return {"left": left, "right": right, "trapezoid": (left + right) / 2}


def ledger(run, tariff):
    hourly = []
    charges = {node: [] for node in SOURCES}
    origin = datetime.fromisoformat(tariff["periods"][0]["start_utc"].replace("Z", "+00:00"))
    for h in range(HOURS):
        start = h * PER_HOUR
        interval = slice(start, start + PER_HOUR + 1)
        samples = run["supply_samples"][interval]
        prices = tariff["periods"][int(h * HOUR >= CUT)]["eur_per_kg"]
        masses = {s: integrals([row["injection_kg_s"][s] for row in samples]) for s in SOURCES}
        kg = {s: masses[s]["trapezoid"] for s in SOURCES}
        for node in SOURCES:
            charges[node].append(kg[node] * prices[node])
        purchase = {method: fsum(masses[s][method] * prices[s] for s in SOURCES) for method in METHODS}
        delivered = fsum(series[h] for series in run["measured_kg"].values())
        fuel = integrals([q for _, q in run["fuel_samples_s_kg_s"][interval]])["trapezoid"]
        change = samples[-1]["linepack_kg"] - samples[0]["linepack_kg"]
        error = fsum(kg.values()) - delivered - fuel - change
        require(abs(error) <= LIMIT_KG, f"Écart externe de {error:.6f} kg à l’heure {h + 1}")
        hourly.append({"start_s": h * HOUR, "start_utc": (origin + timedelta(hours=h)).strftime("%Y-%m-%dT%H:%M:%SZ"),
                       "injection_kg": kg, "delivered_kg": delivered,
                       "fuel_kg": fuel, "stock_change_kg": change, "external_error_kg": error,
                       "purchase_eur": purchase})
    error = fsum(row["external_error_kg"] for row in hourly)
    require(abs(error) <= LIMIT_KG, f"Écart externe de {error:.6f} kg sur 49 h")
    fuel = fsum(row["fuel_kg"] for row in hourly)
    require(abs(fuel - run["fuel_kg"][2]) <= MASS_KG, "Cumul de combustible incohérent")
    operating = fsum(day["operating_eur"] for day in tariff["periods"])
    purchase = {s: fsum(charges[s]) for s in SOURCES}
    # CS4 is gas-driven, with zero electric input verified at every observation.
    amounts = {m: fsum(row["purchase_eur"][m] for row in hourly) + operating for m in METHODS}
    require(all(map(finite, amounts.values())), "Montant non fini")
    return {"hourly": hourly, "injection_kg": {s: fsum(r["injection_kg"][s] for r in hourly) for s in SOURCES},
            "fuel_kg": fuel, "delivered_kg": fsum(r["delivered_kg"] for r in hourly),
            "max_abs_hourly_error_kg": max(abs(r["external_error_kg"]) for r in hourly),
            "external_error_kg": error, "purchase_eur": purchase, "electricity_eur": 0,
            "operating_eur": operating, "amount_eur": amounts}


def audit(frozen, first, second, baseline, model, tariff):
    check_tariff(tariff)
    checked = verify(frozen, first, second, baseline, for_plan=True)
    require(checked["status"] == "checked", "Contrôles hydrauliques ou de service refusés")
    proof = first["evidence"]
    a, b = proof["A"], proof["B"]
    for run in (a, b):
        check_model(run, model)
    report = {"schema_version": "gazflow-plan49-purchases/v1", "scope": "synthetic_gross_purchases",
              "service_report": checked, "tariff": tariff, "external_limit_kg": LIMIT_KG,
              "integration": "trapezoid_300s", "savings_eur": None}
    if all("supply_samples" not in run for run in (a, b)):
        # Historical evidence shows the scale of the missing term, never a metered purchase.
        imposed = END * fsum(proof["inputs"]["imposed_injection_kg_s"].values())
        gap = {key: run["boundary_kg"] + checked["service"]["requested_kg"] + run["fuel_kg"][2] - imposed
               for key, run in (("A", a), ("B", b))}
        return dict(report, status="unavailable", reason="missing_supply_samples",
                    missing_samples_per_run=STEPS + 1, implied_unobserved_kg=gap)
    for run in (a, b):
        check_samples(proof["inputs"], proof["opening_kg"], run)
    prefix = CUT // STEP + 1
    require(all(a[key][:prefix] == b[key][:prefix] for key in ("supply_samples", "fuel_samples_s_kg_s")),
            "Achats, combustible ou stock modifiés jusqu’à la coupure")
    runs = {name: ledger(proof[name], tariff) for name in ("A", "B")}
    report.update(status="estimated", runs=runs)
    costs_a, costs_b = (runs[name]["amount_eur"] for name in ("A", "B"))
    if checked["stock_delta_kg"] < 0:
        report["reason"] = "lower_closing_stock_in_B"
    elif max(costs_b.values()) >= min(costs_a.values()):
        report["reason"] = "no_robust_saving_in_B"
    else:
        report["savings_eur"] = costs_a["trapezoid"] - costs_b["trapezoid"]
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--b14", type=Path, required=True)
    parser.add_argument("--tarif", type=Path, required=True)
    for name in ("entrees", "premier", "second"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    try:
        require(not args.premier.samefile(args.second), "Deux journaux de processus distincts sont requis")
        paths = (args.entrees, args.premier, args.second)
        markers = ("PLAN49-INPUT", "PLAN49-RUN", "PLAN49-RUN")
        records, seals = zip(*(read_record(file, marker, successful_test=True) for file, marker in zip(paths, markers)))
        raw = args.tarif.read_bytes()
        report = audit(*records, *b14_reference(args.b14), load_json(raw))
        report.update(b14_sha256=B14_V1, tariff_sha256=sha256(raw).hexdigest(),
                      journals_sha256=dict(zip(("inputs", "first", "second"), seals)))
        print(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False))
        return int(report["savings_eur"] is None)
    except (OSError, ValueError, TypeError, KeyError, AttributeError, IndexError, OverflowError) as error:
        parser.exit(2, f"Achats sur 49 h non vérifiables ({error})\n")


if __name__ == "__main__":
    raise SystemExit(main())
