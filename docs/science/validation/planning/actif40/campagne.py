#!/usr/bin/env python3
"""GasLib-582, deux journées actives d'un seul tenant, à service identique."""
import argparse
from copy import deepcopy
from decimal import Decimal as D, localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "decision38"
sys.path.insert(0, str(BASE))
import decision582 as ref
from decision582 import require, c12
from oracle582 import PI, difference

SHA = "7a9e3b7014ee3c7ef969a4bb279aa57397025b9373256af22f042c2f89380da4"
RAW = (HERE / "protocole.json").read_bytes()
SPEC = json.loads(RAW)
require(sha256(RAW).hexdigest() == SHA and SPEC["base_sha256"] == ref.STRICT_SHA, "protocole")
DAY, DT, END = c12.HORIZON, SPEC["step_s"], SPEC["seconds"]
N = DAY // DT
TRIALS = ("hold", "quarter")
REVISION = ("quarter", "switch")
REV_SHA = "b487ee291a0b29ea653356eca3c300523948517cf32ffb27c64b026fe16829d2"
REV_RAW = (HERE / "revision.json").read_bytes()
REV = json.loads(REV_RAW)
require(sha256(REV_RAW).hexdigest() == REV_SHA and REV["base_sha256"] == SHA, "protocole J2")
LIMIT = c12.L["absolute_cumulative_solver_balance_kg"]
HOURS = ref.SPEC["hours"] + [h+24 for h in ref.SPEC["hours"][1:]]
SCHEDULE = {
    "switch": "2990333cd1066c17ca828cd0db70e42136e78430941477fb7b86d4c9d2127372",
    "hold": "78ac9dfe741be91cf99eccf6eda36fa421d2e39c733fa45f75b92a6fa9f67988",
    "quarter": "3455307ca8ac6a4c9db60abf74f3a75935120e60360096220127a02a7c603853",
}
TARIFFS = {
    "hypothese.json": "754014230cf4b424053cd32ebc3f704a6d01c11ca7eee4f0ca70ac0437525862",
    "sensibilite.json": "cbc53bc126dd482a72d621332f188ed71e4ab77b292940bae93f156a18202ca2",
}
for filename, expected in TARIFFS.items():
    require(sha256((BASE / filename).read_bytes()).hexdigest() == expected, "tarif modifié")
PRICES = ref.read_tariff((BASE / "hypothese.json").read_bytes())
PREMIUM = ref.premium_window((BASE / "sensibilite.json").read_bytes(), DT)


def command(trial, t):
    plan = ("quarter" if t <= DAY else "hold") if trial == "switch" else trial
    return ref.target(plan, t % DAY)


def program(header):
    """Check all eleven knots and let C12 compare the invariant controls to the steady point."""
    trial = header["trial"]
    require(header["stamp"]["boundaries_sha256"] == SCHEDULE[trial], "empreinte des commandes")
    normalized = deepcopy(header)
    knots = normalized["schedule"]["knots"]
    require(len(knots) == len(HOURS), "nombre de commandes")
    for h, knot in zip(HOURS, knots):
        valve = knot["conditions"]["regulation"][ref.VALVE]
        require(knot["time_s"] == h*3600 and
                valve[ref.SETTING] == command(trial, h*3600), "consigne ou heure")
        valve[ref.SETTING] = 4.8e6
    for key, value in (("gross_j_kg", ref.PCS), ("net_j_kg", ref.PCI)):
        c12.near(header[key], value, 1e-6, key)
    stamp = normalized["stamp"]
    solver = stamp["solver_options"]
    require(solver["relative_tolerance"] == solver["continuity_tolerance"] == 1e-12
            and solver["step_control"]["max_seconds"] == DT, "Newton ou pas")
    solver["relative_tolerance"] = 1e-8
    solver["step_control"]["max_seconds"] = c12.DT
    stamp["boundaries_sha256"] = c12.SCHEDULES["hold"]
    normalized["trial"] = "hold"
    return normalized


def volumes(data):
    c12.base.read_xml(data)
    xml = ET.parse(data / "GasLib-582-v2-20211129.net")
    return {e.get("id"): PI * (D(e.find("{*}diameter").get("value"))/2000)**2
            * D(e.find("{*}length").get("value")) * 1000 for e in xml.findall(".//{*}pipe")}


def integrate(rows, key):
    return DT * fsum(r[key] for r in rows)


def check_continuity(rows):
    # The observed Euler state uses one binary64 addition per accepted step.
    cumulative = 0.
    for r in rows:
        cumulative += r["step_error_kg"]
        require(r["cumulative_error_kg"] == cumulative, f"rupture du cumul à {r['t']} s")


def hourly(rows):
    check_continuity(rows)
    n = 3600 // DT
    require(len(rows) == END // DT and all(r["t"] == (i+1)*DT for i, r in enumerate(rows)),
            "grille continue")
    bins = []
    for i in range(0, len(rows), n):
        slot = rows[i:i+n]
        t = i * DT
        bins.append(dict(start_s=t, premium=PREMIUM["from_s"] <= t % DAY < PREMIUM["to_s"],
                         supply_kg=integrate(slot, "supply_kg_s"),
                         fuel_kg=integrate(slot, "fuel_kg_s"),
                         delivery_kg=integrate(slot, "served_kg_s"),
                         drive_mwh_pci=integrate(slot, "power_w")/ref.J_MWH,
                         shaft_mwh=integrate(slot, "shaft_w")/ref.J_MWH,
                         closing_kg=slot[-1]["stock_kg"]))
    return bins


def totals(rows, opening, previous_error, differential):
    supply, delivery, fuel = (integrate(rows, k) for k in ("supply_kg_s", "served_kg_s", "fuel_kg_s"))
    closing = rows[-1]["stock_kg"]
    external = DT * sum(r["external"] for r in rows)
    out = dict(opening_kg=opening, closing_kg=closing, change_kg=closing-opening,
               supply_kg=supply, delivery_kg=delivery, fuel_kg=fuel,
               balance_kg=supply-delivery-fuel-(closing-opening),
               solver_balance_kg=rows[-1]["cumulative_error_kg"]-previous_error,
               summed_errors_kg=fsum(r["step_error_kg"] for r in rows),
               differential_change_kg=float(differential),
               independent_defect_kg=float(differential-external),
               shaft_mwh=integrate(rows, "shaft_w")/ref.J_MWH,
               drive_mwh_pci=integrate(rows, "power_w")/ref.J_MWH)
    for k in ("opening", "closing", "supply", "delivery", "fuel", "balance"):
        out[k+"_mwh_pcs"] = out[k+"_kg"] * ref.PCS/ref.J_MWH
    return out


def closure(run, target):
    c12.check_totals(run["supply_kg"], run["delivery_kg"], run["fuel_kg"], run["change_kg"], target)
    require(abs(run["balance_mwh_pcs"]) <= ref.BAL*ref.PCS/ref.J_MWH, "bilan PCS")
    for key in ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg"):
        require(abs(run[key]) <= LIMIT, key)
    c12.near(run["drive_mwh_pci"], run["fuel_kg"]*ref.PCI/ref.J_MWH,
             ref.BAL*ref.PCI/ref.J_MWH, "énergie d'entraînement")


def prefix_check(path, trial):
    """The extended horizon must preserve every sample of the prior strict 24 h replay."""
    trial = "quarter" if trial == "switch" else trial
    previous = json.loads((BASE / "quarterstrict.json").read_bytes())["runs"][trial]
    digest = sha256()
    with path.open("rb") as stream:
        stream.readline()
        for _ in range(N):
            digest.update(stream.readline())
    require(digest.hexdigest() == previous["samples_sha256"], "première journée modifiée")
    return digest.hexdigest()


def inspect(path, steady, data, trial, geometry):
    module = ref.reader("audit_day")
    module.SHA = REV_SHA if trial == "switch" else SHA
    module.DT, module.HORIZON, module.HOURS = DT, END, HOURS
    module.SPEC.update(step_s=DT, steps=END//DT, horizon_s=END)
    rates, targets, stocks, states, rows = {}, {}, [], [], []
    prefix = sha256()

    class Continuous(module.Day):
        def __init__(self, header, point, xml):
            super().__init__(program(header), point, xml)
            self.trial = trial
            stocks.append(self.initial)
            states.append(header["pipes"])
            for node in self.boundaries:
                if self.nodes[node].tag.endswith("sink"):
                    targets[node] = -self.controls["mass_injection_kg_s"][node]
                    rates[node] = []

        def observe(self, sample, previous):
            time = sample["time_s"]
            setting = command(trial, time)
            self.controls["regulation"][ref.VALVE][ref.SETTING] = setting
            inventory, r = super().observe(sample, previous)
            c12.near(sample["p"]["innode_416"], setting, c12.PA, "pression du régulateur")
            require(sample["modes"][ref.VALVE] == {"element": "regulator", "mode": {"pressure": "regulating"}},
                    "mode du régulateur")
            ref.cost.station_rates(sample["station"], c12.MASS)
            drive, = sample["station"]["drives"]
            c12.near(drive["net_calorific_value_j_kg"], ref.PCI, 1e-6, "PCI")
            flows = sample["injections"]
            for node in rates:
                value = -flows.get(node, 0.)
                c12.near(value, targets[node], ref.SPEC["service_step_limit_kg_s"], node)
                rates[node].append(value)
            if time <= ref.SPEC["common_prefix_s"]:
                prefix.update(json.dumps(sample, sort_keys=True, allow_nan=False).encode())
            if time % DAY == 0:
                stocks.append(inventory)
                states.append(sample["pipes"])
            r["external"] = sum(D(q) for q in flows.values() if q) - D(r["fuel_kg_s"])
            rows.append(r)
            return inventory, r

    module.Day = Continuous
    audit = module.audit(path, steady, data, trial)
    require(audit["warnings"] == [f"shortPipe_{i}: indeterminate lossless circulation set to zero"
                                  for i in (61, 71, 73)], "avertissements inattendus")
    require(len(stocks) == 3 and all(len(s) == 278 for s in stocks), "inventaires")
    report = {key: audit[key] for key in (
        "journal_sha256", "samples_sha256", "source_sha256", "steps", "min_nomination_margin_pa",
        "node", "warnings", "extrema", "runtime_s", "peak_kib", "rejected_mutations", "failures")}
    report.update(prefix_sha256=prefix.hexdigest(), first_day_sha256=prefix_check(path, trial),
                  hourly=hourly(rows))
    for label, i, j in (("day1", 0, 1), ("day2", 1, 2), ("full", 0, 2)):
        run = totals(rows[i*N:j*N], fsum(stocks[i].values()),
                     rows[i*N-1]["cumulative_error_kg"] if i else 0.,
                     difference(states[i], states[j], geometry))
        report[label] = run
        errors = [abs(DT*fsum(rates[k][i*N:j*N]) - (j-i)*DAY*q) for k, q in targets.items()]
        run["max_delivery_error_per_sink_kg"] = max(errors)
        try:
            require(max(errors) <= c12.L["daily_delivery_error_kg"], "livraison par sortie")
            closure(run, (j-i)*DAY*fsum(targets.values()))
        except ValueError as exc:
            report["failures"].append(f"{label} / {exc}")
    return report, rates, stocks


def tariffs(runs):
    """Apply the synthetic surcharge to actual time buckets. Fuel is included at entry."""
    first_trial, variant = runs
    # The reference account in decision38 is named "hold". Fixed charges are zero for every plan.
    require(all(v == 0 for v in PRICES["operating_eur"].values()), "charges de manœuvre")
    plain = ref.economics({"hold": runs[first_trial]["full"], variant: runs[variant]["full"]},
                          PRICES, variant)
    delta_key = first_trial + "_minus_variant_eur"
    if first_trial != "hold":
        plain[delta_key] = plain.pop("hold_minus_variant_eur")
        original = plain["accounts"]
        plain["accounts"] = {first_trial: original["hold"], variant: original[variant]}
        plain["hypothesis"] = deepcopy(PRICES)
        plain["hypothesis"]["operating_eur"] = dict.fromkeys(runs, 0)
        if plain["decision"] == "hold":
            plain["decision"] = first_trial
    for trial, run in runs.items():
        for key in ("supply_kg", "fuel_kg", "delivery_kg"):
            c12.near(fsum(s[key] for s in run["hourly"]), run["full"][key], ref.BAL, key)
    result = {"constant": plain}
    for name, first in (("daily", 0), ("second_day_only", DAY)):
        accounts = deepcopy(plain["accounts"])
        for trial, account in accounts.items():
            slots = [slot for slot in runs[trial]["hourly"] if slot["premium"] and slot["start_s"] >= first]
            require(len(slots) == (END-first)//DAY*6, "créneaux manquants")
            premium_kg = fsum(s["supply_kg"] for s in slots)
            extra_eur = premium_kg*PREMIUM["premium_eur_kg"]
            # A station's withdrawals cannot be traced to a purchase hour in this model.
            account["fuel_at_base_price_eur"] = account.pop("included_fuel_eur")
            account["purchase_eur"] += extra_eur
            account.update(premium_supply_kg=premium_kg, premium_eur=extra_eur,
                           net_eur=account["net_eur"]+extra_eur)
        a, b = accounts.values()
        gain = a["net_eur"]-b["net_eur"]
        delta = b["premium_supply_kg"]-a["premium_supply_kg"]
        floor = 2*ref.BAL*max(PRICES["purchase_eur_kg"]+PREMIUM["premium_eur_kg"],
                              PRICES["terminal_eur_kg"])
        result[name] = dict(accounts=accounts, premium=PREMIUM, first_day=first//DAY+1,
                            extra_supply_kg=delta, **{delta_key: gain},
                            numerical_floor_eur=floor,
                            decision=(variant if gain > 0 else first_trial) if abs(gain) > floor else None)
    return result


def decide(runs):
    failures = [f"{t} / {reason}" for t in runs for reason in runs[t]["failures"]]
    if not failures:
        for period in ("day1", "day2", "full"):
            try:
                ref.check_stock(*(runs[t][period] for t in runs))
            except ValueError as exc:
                failures.append(f"{period} / {exc}")
                break
    return dict(failures=failures, economics=None if failures else tariffs(runs))


def deliveries(service, runs):
    """Report each served outlet without publishing XML or nodal trajectories."""
    by_sink = {}
    for node in sorted(next(iter(service.values()))):
        mass = {t: DT*fsum(service[t][node]) for t in runs}
        if any(mass.values()):
            by_sink[node] = {t: dict(kg=q, mwh_pcs=q*ref.PCS/ref.J_MWH) for t, q in mass.items()}
    for t in runs:
        c12.near(fsum(s[t]["kg"] for s in by_sink.values()), runs[t]["full"]["delivery_kg"],
                 c12.L["daily_delivery_error_kg"], "livraison totale")
    return by_sink


def check_prefix(paths):
    """Match raw sample lines up to and including 27 h, then require a genuine change."""
    length = REV["common_prefix_s"] // DT
    digest = sha256()
    with paths[0].open("rb") as a, paths[1].open("rb") as b:
        a.readline()
        b.readline()
        for i in range(1, length + 1):
            line = a.readline()
            require(line and line == b.readline(), f"passé modifié à {i*DT} s")
            digest.update(line)
        x, y = a.readline(), b.readline()
        require(x and y and x != y, "absence de bifurcation après 27 h")
    return dict(samples=length, first_difference_s=(length+1)*DT, samples_sha256=digest.hexdigest())


def compare(steady, data, files, trials=TRIALS):
    require(not files[0].samefile(files[1]), "journaux identiques")
    runs, service, spatial = {}, {}, {}
    with localcontext() as ctx:
        ctx.prec = 75
        geometry = volumes(data)
        for t, path in zip(trials, files, strict=True):
            runs[t], service[t], spatial[t] = inspect(path, steady, data, t, geometry)
    a, b = runs.values()
    require(a["source_sha256"] == b["source_sha256"] and a["prefix_sha256"] == b["prefix_sha256"],
            "origine ou passé modifié")
    checked = []
    for day in range(2):
        portions = [{k: series[day*N:(day+1)*N] for k, series in service[t].items()} for t in trials]
        checked.append(ref.check_service(*portions, DT))
    deltas = []
    for i, (x, y) in enumerate(zip(*spatial.values(), strict=True)):
        require(x.keys() == y.keys(), "conduites différentes")
        delta = max(abs(x[k]-y[k]) for k in x)
        require(i or delta == 0, "stocks initiaux différents")
        deltas.append(delta)
    extra = {}
    if trials == REVISION:
        extra.update(revision_sha256=REV_SHA, shared=check_prefix(files))
    return dict(schema="gazflow-actif40/v1", protocol_sha256=SHA, step_s=DT,
                newton_tolerance=ref.STRICT["transient_relative_tolerance"],
                gross_j_kg=ref.PCS, net_j_kg=ref.PCI, service_by_day=checked,
                tariff_sha256=TARIFFS, delivered_active_sinks=deliveries(service, runs),
                max_pipe_delta_kg=deltas, runs=runs, **extra, **decide(runs))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", action="store_true", help="Comparer quarter puis switch")
    for key in ("steady", "data", "reference", "candidate"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    try:
        report = compare(args.steady, args.data, (args.reference, args.candidate),
                         REVISION if args.revision else TRIALS)
        print(json.dumps(report, indent=2, allow_nan=False, ensure_ascii=False))
        return 1 if report["failures"] else 0
    except (OSError, KeyError, ValueError, IndexError, TypeError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    sys.exit(main())
