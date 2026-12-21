#!/usr/bin/env python3
"""Décider entre deux consignes du régulateur 21 à soutirages constants."""
import argparse
import copy
from hashlib import sha256
import importlib.util
import json
from math import fsum, isfinite
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = HERE.parents[1] / "nominations" / "c12-day582"
SHA = "4e48f29697fa075cf620e4f630f168cbdff98da5ace57ab7cabb2d99a09e3c90"
RAW = (HERE / "protocole.json").read_bytes()
SPEC = json.loads(RAW)
VALVE = SPEC["valve"]
SETTING = "pressure_setpoint_pa_abs"
TRIALS = ("hold", "raise", "half", "quarter")
EXTRA_SHA = "1277fc1bb2feaf2f8f584bf223135426c1e8da65a0e211823149c9af29828650"
EXTRA_RAW = (HERE / "variantes.json").read_bytes()
EXTRA = json.loads(EXTRA_RAW)
STRICT_SHA = "c6d720d9d8a84a113aa68186d9c3fef6808ebbd5a3ae3231f561aa82e1af37d9"
STRICT_RAW = (HERE / "newton.json").read_bytes()
STRICT = json.loads(STRICT_RAW)
J_MWH = 3.6e9


def require(ok, message):
    if not ok:
        raise ValueError(message)


def reader(file):
    spec = importlib.util.spec_from_file_location(file, BASE / (file + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


c12 = reader("audit_day")
cost = reader("audit_cost")
require(sha256(RAW).hexdigest() == SHA and SPEC["base_sha256"] == c12.SHA, "protocole")
require(sha256(EXTRA_RAW).hexdigest() == EXTRA_SHA and EXTRA["base_sha256"] == SHA, "variantes")
require(sha256(STRICT_RAW).hexdigest() == STRICT_SHA and STRICT["base_sha256"] == EXTRA_SHA, "Newton")
BAL = c12.L["independent_day_balance_kg"]


def target(trial, t):
    require(trial in TRIALS and 0 <= t <= c12.HORIZON, "essai ou instant inconnu")
    if trial == "hold":
        return 4.8e6
    hours = SPEC["hours"]
    pressure = SPEC["pressure_pa_abs"] if trial == "raise" else EXTRA[trial + "_pa_abs"]
    for i, end in enumerate(hours[1:]):
        if t <= 3600 * end:
            f = (t / 3600 - hours[i]) / (end - hours[i])
            return pressure[i] + f * (pressure[i+1] - pressure[i])


def check_service(before, after, step):
    require(before.keys() == after.keys() and before, "clients différents")
    max_rate = max_mass = 0.
    count = 3600 // step
    for node in before:
        a, b = before[node], after[node]
        require(len(a) == len(b) == c12.HORIZON // step, f"série incomplète à {node}")
        errors = [x - y for x, y in zip(a, b)]
        require(all(isfinite(q) and abs(q) <= SPEC["service_step_limit_kg_s"] for q in errors),
                f"service au pas à {node}")
        max_rate = max(max_rate, *map(abs, errors))
        for start in range(0, len(errors), count):
            mass = abs(step * fsum(errors[start:start + count]))
            require(mass <= SPEC["service_hour_limit_kg"], f"service horaire à {node}")
            max_mass = max(mass, max_mass)
    return dict(exit_count=len(before), active_exits=sum(any(row) for row in before.values()),
                max_flow_delta_kg_s=max_rate, max_hourly_delta_kg=max_mass,
                max_hourly_delta_mwh_pcs=max_mass * PCS / J_MWH)


def check_stock(a, b):
    for unit in ("kg", "mwh_pcs"):
        x, y = (row["closing_" + unit] for row in (a, b))
        opening = a["opening_" + unit]
        require(opening == b["opening_" + unit] and 0 < opening <= min(x, y)
                and all(map(isfinite, (x, y))), "stock inférieur ou départ différent en " + unit)
        require(abs(x - y) <= SPEC["stock_relative_limit"] * max(x, y),
                "stocks de clôture non équivalents en " + unit)


def read_tariff(raw):
    def unique(pairs):
        values = dict(pairs)
        require(len(values) == len(pairs), "clé du barème dupliquée")
        return values
    return json.loads(raw, object_pairs_hook=unique)


def economics(runs, prices, variant):
    check_stock(runs["hold"], runs[variant])
    require(isinstance(prices, dict) and prices.keys() == {"scenario", "purchase_eur_kg", "terminal_eur_kg",
                              "electricity_eur_mwh", "operating_eur"}
            and prices["scenario"] == "synthetic" and isinstance(prices["operating_eur"], dict)
            and prices["operating_eur"].keys() == {"hold", "raise"},
            "barème hypothétique incomplet")
    gas, terminal = prices["purchase_eur_kg"], prices["terminal_eur_kg"]
    require(all(type(x) in (int, float) and isfinite(x) and x >= 0
                for x in (gas, terminal, prices["electricity_eur_mwh"], *prices["operating_eur"].values())),
            "prix négatif ou invalide")
    accounts = {}
    for trial in ("hold", variant):
        run = runs[trial]
        purchases = run["supply_kg"] * gas
        credit = (run["closing_kg"] - run["opening_kg"]) * terminal
        charges = prices["operating_eur"]["hold" if trial == "hold" else "raise"]
        net = purchases + charges - credit
        require(isfinite(net), "coût non fini")
        accounts[trial] = dict(purchase_eur=purchases, included_fuel_eur=run["fuel_kg"] * gas,
                               electricity_eur=0., operating_eur=charges,
                               inventory_change_eur=credit, net_eur=net)
    gain = accounts["hold"]["net_eur"] - accounts[variant]["net_eur"]
    require(isfinite(gain), "écart non fini")
    floor = 2 * BAL * max(gas, terminal)
    choice = (variant if gain > 0 else "hold") if abs(gain) > floor else None
    return dict(hypothesis=prices, accounts=accounts, hold_minus_variant_eur=gain,
                decision=choice, numerical_floor_eur=floor)


# Gaz H of composition.rs, calorific.rs at 0 °C. Both journals must reproduce these.
PCS, PCI = 54280064.90182892, 48854025.61417161
SCHEDULES = {
    "hold": c12.SCHEDULES["hold"],
    "raise": "3565db43f7e8018df049b8d6f108cebfbef46472439c5db2bfa63308ca8a93b1",
    "half": "916fc69944b749a057f22b2116c7024124a4f4ddf68e7fe028f01753a1c29f96",
    "quarter": "3353ad04dc7a0b0e444ecb2c4b8a6629a815978390438d0abad62eb7d638f133",
}


def check_program(header, step, strict=False):
    trial = header["trial"]
    require(trial in TRIALS, "consigne inconnue")
    for key, value in (("gross_j_kg", PCS), ("net_j_kg", PCI)):
        c12.near(header[key], value, 1e-6, key)
    require(header["stamp"]["boundaries_sha256"] == SCHEDULES[trial], "empreinte du programme")
    require(header["stamp"]["solver_options"]["step_control"]["max_seconds"] == step, "pas")
    if strict:
        require(trial in STRICT["trials"] and step == STRICT["step_s"] and
                header["stamp"]["solver_options"]["relative_tolerance"] == STRICT["transient_relative_tolerance"],
                "tolérance de Newton")
    for knot in header["schedule"]["knots"]:
        command = knot["conditions"]["regulation"][VALVE]
        require(command[SETTING] == target(trial, knot["time_s"]), "consigne modifiée")


def premium_window(raw, step):
    window = read_tariff(raw)
    require(isinstance(window, dict) and window.keys() == {"scenario", "from_s", "to_s", "premium_eur_kg"}
            and window["scenario"] == "synthetic", "scénario de sensibilité")
    start, stop, price = window["from_s"], window["to_s"], window["premium_eur_kg"]
    require(type(start) == type(stop) == int and 0 <= start < stop <= c12.HORIZON
            and start % step == stop % step == 0, "créneau de prix non aligné")
    require(type(price) in (float, int) and isfinite(price) and price >= 0, "majoration")
    return window


def inspect(path, steady, data, trial, step, window=None, strict=False):
    # Isolated copy of the validated C12 reader. Only the regulator varies.
    module = reader("audit_day")
    require(step in (150, 300), "pas inattendu")
    module.SHA = SHA if step == 300 and trial in ("hold", "raise") else EXTRA_SHA
    if strict:
        module.SHA = STRICT_SHA
    module.DT = step
    module.SPEC.update(step_s=step, steps=c12.HORIZON // step)
    service = {}
    prefix = sha256()
    anchor, premium = [], []
    spatial = {}

    class Day(module.Day):
        def __init__(self, header, point, xml):
            check_program(header, step, strict)
            # Check every remaining field against the original hold specification.
            constant = copy.deepcopy(header)
            constant["trial"] = "hold"
            if strict:
                constant["stamp"]["solver_options"]["relative_tolerance"] = 1e-8
            constant["stamp"]["solver_options"]["step_control"]["max_seconds"] = c12.DT
            constant["stamp"]["boundaries_sha256"] = c12.SCHEDULES["hold"]
            for knot in constant["schedule"]["knots"]:
                knot["conditions"]["regulation"][VALVE][SETTING] = 4.8e6
            super().__init__(constant, point, xml)
            self.trial = trial
            for key in self.boundaries:
                if self.nodes[key].tag.endswith("sink"):
                    service[key] = []

        def observe(self, sample, previous):
            time = sample["time_s"]
            setting = target(trial, time)
            self.controls["regulation"][VALVE][SETTING] = setting
            stocks, metrics = super().observe(sample, previous)
            if time <= SPEC["common_prefix_s"]:
                prefix.update(json.dumps(sample, sort_keys=True, allow_nan=False).encode())
            c12.near(sample["p"]["innode_416"], setting, c12.PA, "pression du régulateur")
            cost.station_rates(sample["station"], c12.MASS)
            drive, = sample["station"]["drives"]
            c12.near(drive["net_calorific_value_j_kg"], PCI, 1e-6, "PCI entraînement")
            flows = sample["injections"]
            for key, series in service.items():
                rate = -flows.get(key, 0.)
                c12.near(rate, -self.controls["mass_injection_kg_s"][key],
                         SPEC["service_step_limit_kg_s"], key)
                series.append(rate)
            anchor.append(flows[c12.ANCHOR])
            if window and window["from_s"] < time <= window["to_s"]:
                premium.append(metrics["supply_kg_s"])
            if time == c12.HORIZON:
                spatial.update(stocks)
            return stocks, metrics

    module.Day = Day
    report = module.audit(path, steady, data, trial)
    require(report["warnings"] == [f"shortPipe_{i}: indeterminate lossless circulation set to zero"
                                   for i in (61, 71, 73)], "avertissements inattendus")
    opening, closing = report["initial_kg"], report["final_kg"]
    keys = ("accepted", "failures", "journal_sha256", "samples_sha256", "source_sha256", "steps", "supply_kg", "delivery_kg",
            "fuel_kg", "shaft_mwh", "drive_input_mwh", "balance_kg", "solver_balance_kg",
            "max_delivery_error_per_sink_kg", "min_nomination_margin_pa", "node",
            "extrema", "warnings", "runtime_s", "peak_kib")
    summary = {k: report[k] for k in keys}
    summary.update(prefix_sha256=prefix.hexdigest(), opening_kg=opening, closing_kg=closing,
                   change_kg=closing-opening, anchor_supply_kg=step*fsum(anchor))
    for key in ("opening", "closing", "supply", "delivery", "fuel"):
        summary[key+"_mwh_pcs"] = summary[key+"_kg"] * PCS / J_MWH
    if window:
        require(step * len(premium) == window["to_s"] - window["from_s"], "achats manquants")
        summary["premium_window_supply_kg"] = step * fsum(premium)
    return summary, service, spatial


def sensitivity(runs, prices, variant, window):
    a, b = [runs[name]["premium_window_supply_kg"] for name in ("hold", variant)]
    extra = b - a
    base = economics(runs, prices, variant)
    gain = base["hold_minus_variant_eur"] - window["premium_eur_kg"] * extra
    tolerance = 2 * BAL * max(prices["purchase_eur_kg"] + window["premium_eur_kg"], prices["terminal_eur_kg"])
    require(isfinite(gain) and isfinite(tolerance), "sensibilité non finie")
    choice = (variant if gain > 0 else "hold") if abs(gain) > tolerance else None
    return dict(hypothesis=window, extra_supply_kg=extra, hold_minus_variant_eur=gain,
                decision=choice, numerical_floor_eur=tolerance,
                break_even_premium_eur_kg=base["hold_minus_variant_eur"]/extra if abs(extra) > 2 * BAL else None)


def compare(files, steady, data, variant, step, tariff, premium=None, strict=False):
    window = premium_window(premium, step) if premium is not None else None
    require(variant in TRIALS[1:] and not files[0].samefile(files[1]), "journaux ou variante")
    runs, service, spatial = {}, {}, {}
    for trial, log in zip(("hold", variant), files):
        runs[trial], service[trial], spatial[trial] = inspect(log, steady, data, trial, step, window, strict)
    a, b = runs.values()
    require(a["source_sha256"] == b["source_sha256"] and a["prefix_sha256"] == b["prefix_sha256"],
            "origine ou passé modifié")
    checked = check_service(*service.values(), step)
    require(spatial["hold"].keys() == spatial[variant].keys() and len(spatial[variant]) == 278,
            "inventaire incomplet")
    max_pipe = max(abs(x - spatial[variant][k]) for k, x in spatial["hold"].items())
    reasons = [f"{k} / {reason}" for k, r in runs.items() for reason in r["failures"]]
    report = dict(schema="gazflow-decision582/v1", variant=variant, step_s=step,
                  protocols=[SHA, EXTRA_SHA], tariff_sha256=sha256(tariff).hexdigest(),
                  gross_j_kg=PCS, net_j_kg=PCI, service=checked, runs=runs,
                  max_pipe_closing_delta_kg=max_pipe, failures=reasons, economics=None)
    if strict:
        report["protocols"].append(STRICT_SHA)
        report["newton_tolerance"] = STRICT["transient_relative_tolerance"]
    if not reasons:
        try:
            report["economics"] = economics(runs, read_tariff(tariff), variant)
        except ValueError as exc:
            reasons.append(str(exc))
    if window and report["economics"]:
        report["sensitivity"] = sensitivity(runs, read_tariff(tariff), variant, window)
        report["sensitivity"]["sha256"] = sha256(premium).hexdigest()
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stationary", type=Path)
    parser.add_argument("data", type=Path)
    parser.add_argument("hold", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("variant", choices=TRIALS[1:])
    parser.add_argument("--step", type=int, choices=[150, 300], default=300)
    parser.add_argument("--tariff", type=Path, required=True)
    parser.add_argument("--premium", type=Path)
    parser.add_argument("--strict", action="store_true", help="essai de Newton resserré à 150 s")
    args = parser.parse_args()
    try:
        report = compare((args.hold, args.candidate), args.stationary, args.data,
                         args.variant, args.step, args.tariff.read_bytes(),
                         args.premium.read_bytes() if args.premium else None, args.strict)
        print(json.dumps(report, indent=2, allow_nan=False, ensure_ascii=False))
        return int(not report["economics"] or not report["economics"]["decision"])
    except (OSError, ValueError, KeyError, TypeError, ArithmeticError, IndexError, AttributeError) as exc:
        parser.exit(2, f"Comparaison impossible ({exc})\n")


if __name__ == "__main__":
    raise SystemExit(main())
