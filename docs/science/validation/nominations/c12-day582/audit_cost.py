#!/usr/bin/env python3
"""Reconstitue les flux économiques des deux journées C12 déjà auditées."""
import argparse
from hashlib import sha256
import json
from math import fsum, isfinite
from pathlib import Path

JOULES_PER_MWH = 3.6e9
ANCHOR = "source_28"


def require(condition, label):
    if not condition:
        raise ValueError(label)


def number(value, label):
    require(type(value) in (float, int) and isfinite(value), label)
    return value


def near(value, expected, tolerance, label):
    require(abs(number(value, label) - expected) <= tolerance, label)


def station_rates(station, tolerance):
    require(station["mode"] == "compression" and station["configuration_id"] == "config_2"
            and station["violated_limits"] == [] and len(station["drives"]) == 1, "station 5")
    drive, = station["drives"]
    require(drive["drive_id"] == "drive_1" and drive["electrical_input_w"] == 0,
            "entraînement au gaz uniquement")
    fuel = number(station["fuel_kg_s"], "combustible")
    shaft = number(drive["shaft_power_w"], "puissance mécanique")
    heat = number(drive["input_power_w"], "puissance thermique du combustible")
    lhv = number(drive["net_calorific_value_j_kg"], "PCI du combustible")
    require(fuel > 0 and 0 < shaft <= heat and lhv > 0, "grandeurs de l’entraînement")
    near(station["m_in_kg_s"] - station["m_out_kg_s"], fuel, tolerance, "bilan station")
    near(drive["fuel_kg_s"], fuel, tolerance, "combustible entraînement")
    near(heat / lhv, fuel, tolerance, "bilan PCI")
    return fuel, shaft, heat


def read_day(journal, audit_path, trial, spec, protocol_sha):
    audit = json.loads(audit_path.read_bytes())
    require(audit["trial"] == trial and audit["accepted"] is True and audit["failures"] == []
            and audit["protocol_sha256"] == protocol_sha, f"audit hydraulique refusé pour {trial}")
    dt, steps = spec["step_s"], spec["steps"]
    limits = spec["limits"]
    mass_tolerance = limits["independent_day_balance_kg"]
    digest, samples = sha256(), sha256()
    fuel, shaft, heat, supply, delivery, anchor = [], [], [], [], [], []
    sinks = {}
    with journal.open("rb") as stream:
        def read_line():
            raw = stream.readline()
            require(raw, f"journal incomplet pour {trial}")
            digest.update(raw)
            return raw

        header = json.loads(read_line())
        require(header["event"] == "initial" and header["trial"] == trial
                and header["protocol_sha256"] == protocol_sha
                and header["stamp"] == audit["stamp"]
                and header["stamp"]["network_sha256"] == spec["network_sha256"]
                and header["steady_transcript_sha256"] == audit["source_sha256"], "origine du journal")
        for i in range(1, steps + 1):
            raw = read_line()
            samples.update(raw)
            sample = json.loads(raw)
            require(sample["event"] == "sample" and sample["time_s"] == i * dt
                    and sample["detailed"] is True and sample["integrator"] == spec["integrator"],
                    f"pas attendu à {i * dt} s")
            f, w, p = station_rates(sample["station"], limits["flow_kg_s"])
            fuel.append(f)
            shaft.append(w)
            heat.append(p)
            injections = sample["injections"]
            inflows, outflows = [], []
            for node, value in injections.items():
                rate = number(value, f"débit à {node}")
                if rate > 0:
                    require(node.startswith("source_"), "injection hors source")
                    inflows.append(rate)
                if rate < 0:
                    require(node.startswith("sink_"), "soutirage hors client")
                    outflows.append(-rate)
                    sinks.setdefault(node, []).append(-rate)
            supply.append(fsum(inflows))
            delivery.append(fsum(outflows))
            anchor.append(injections[ANCHOR])
        end = json.loads(read_line())
        require(end["event"] == "complete" and end["steps"] == end["stages"] == steps
                and end["rejected"] == 0 and end["reductions"] == [] and not stream.read(1),
                f"fin du calcul {trial}")
    require(digest.hexdigest() == audit["journal_sha256"]
            and samples.hexdigest() == audit["samples_sha256"], "empreinte du journal ou des pas")
    require(audit["steps"] == steps and audit["reductions"] == [] and
            audit["initial_equilibrium"]["is_equilibrium"] is True
            and abs(number(sample["cumulative_error_kg"], "bilan du solveur"))
            <= limits["absolute_cumulative_solver_balance_kg"], "recette transitoire")
    near(sample["cumulative_error_kg"], audit["solver_balance_kg"], 0, "bilan du solveur publié")
    near(sample["linepack_kg"], audit["final_kg"], mass_tolerance, "stock final")
    stock_change = number(audit["final_kg"], "stock final") - number(audit["initial_kg"], "stock initial")
    near(audit["change_kg"], stock_change, mass_tolerance, "variation du stock")
    require(abs(stock_change) <= limits["terminal_inventory_delta_kg"], "variation excessive du stock")
    totals = dict(supply_kg=dt * fsum(supply), delivery_kg=dt * fsum(delivery), fuel_kg=dt * fsum(fuel),
                  shaft_mwh=dt * fsum(shaft) / JOULES_PER_MWH,
                  drive_input_mwh=dt * fsum(heat) / JOULES_PER_MWH, change_kg=stock_change)
    for key in ("supply_kg", "delivery_kg", "fuel_kg"):
        near(audit[key], totals[key], mass_tolerance, key)
    for key in ("shaft_mwh", "drive_input_mwh"):
        near(audit[key], totals[key], 1e-8, key)
    near(totals["delivery_kg"], audit["target_kg"], limits["daily_delivery_error_kg"], "service total")
    require(0 <= number(audit["max_delivery_error_per_sink_kg"], "livraison par client")
            <= limits["daily_delivery_error_kg"], "livraison par client")
    balance = fsum((totals["supply_kg"], -totals["delivery_kg"], -totals["fuel_kg"], -stock_change))
    near(balance, 0, mass_tolerance, "bilan externe")
    totals.update(balance_kg=balance, journal_sha256=audit["journal_sha256"],
                  anchor_supply_kg=dt * fsum(anchor))
    rates = dict(fuel_kg_s=fuel, shaft_w=shaft, drive_input_w=heat, anchor_supply_kg_s=anchor)
    return audit, totals, rates, {node: dt * fsum(series) for node, series in sinks.items()}


def compare(protocol, hold_paths, redistribute_paths, price):
    require(number(price, "prix fictif") >= 0, "prix fictif négatif")
    raw = protocol.read_bytes()
    spec, protocol_sha = json.loads(raw), sha256(raw).hexdigest()
    require(spec["schema"] == "gazflow-582-compression-day/v1" and spec["integrator"] == "implicit_euler"
            and spec["adaptive"] is False and type(spec["steps"]) is int and spec["steps"] > 0
            and spec["step_s"] > 0 and spec["horizon_s"] == spec["step_s"] * spec["steps"],
            "protocole incompatible")
    hold, left, before, left_sinks = read_day(*hold_paths, "hold", spec, protocol_sha)
    changed, right, after, right_sinks = read_day(*redistribute_paths, "redistribute", spec, protocol_sha)
    require(changed["hold_sha256"] == hold["journal_sha256"]
            and hold["source_sha256"] == changed["source_sha256"]
            and hold["initial_kg"] == changed["initial_kg"]
            and hold["stamp"] | {"boundaries_sha256": changed["stamp"]["boundaries_sha256"]} == changed["stamp"],
            "référence, état ou modèle différent")
    require(left_sinks.keys() == right_sinks.keys(), "clients différents")
    for node in left_sinks:
        near(right_sinks[node], left_sinks[node], spec["limits"]["daily_delivery_error_kg"], f"service {node}")
    keys = ("supply_kg", "delivery_kg", "fuel_kg", "shaft_mwh", "drive_input_mwh",
            "change_kg", "anchor_supply_kg")
    delta = {key: right[key] - left[key] for key in keys}
    for totals in (left, right, delta):
        totals["gas_purchase_eur"] = price * totals["supply_kg"]
        totals["closing_stock_change_eur"] = price * totals["change_kg"]
        totals["gas_net_of_stock_eur"] = price * (totals["supply_kg"] - totals["change_kg"])
        totals["fuel_part_eur"] = price * totals["fuel_kg"]
    peak_deltas = {key: max(abs(b - a) for a, b in zip(before[key], after[key])) for key in before}
    return dict(schema="gazflow-c12-day-cost/v1", protocol_sha256=protocol_sha,
                source_sha256=hold["source_sha256"], steps=spec["steps"], step_s=spec["step_s"],
                pricing=dict(gas_eur_per_kg=price, hypothetical=True, electrical_input_mwh=0),
                hold=left, redistribute=right, redistribute_minus_hold=delta,
                max_absolute_observed_rate_delta=peak_deltas,
                compression_equal_at_0_001=dict(
                    fuel_kg=round(left["fuel_kg"], 3) == round(right["fuel_kg"], 3),
                    shaft_mwh=round(left["shaft_mwh"], 3) == round(right["shaft_mwh"], 3),
                    drive_input_mwh=round(left["drive_input_mwh"], 3) == round(right["drive_input_mwh"], 3)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--protocol", type=Path, default=Path(__file__).with_name("protocol.json"))
    parser.add_argument("--gas-eur-kg", type=float, required=True, help="prix fictif constant")
    for trial in ("hold", "redistribute"):
        parser.add_argument(f"{trial}_journal", type=Path)
        parser.add_argument(f"{trial}_audit", type=Path)
    args = parser.parse_args()
    try:
        result = compare(args.protocol, (args.hold_journal, args.hold_audit),
                         (args.redistribute_journal, args.redistribute_audit), args.gas_eur_kg)
        print(json.dumps(result, indent=2, allow_nan=False))
    except (ValueError, KeyError, TypeError, IndexError, OSError, ArithmeticError) as exc:
        parser.exit(1, f"Comparaison refusée. {exc}\n")


if __name__ == "__main__":
    main()
