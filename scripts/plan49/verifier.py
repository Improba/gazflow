#!/usr/bin/env python3
"""Relire une paire GasLib-40 de 49 h et refuser les preuves incomplètes."""

import argparse
from datetime import datetime, timedelta, timezone
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import sys
from zoneinfo import ZoneInfo


PROTOCOL = "gazflow-plan49/v1"
PLAN_EXPORT = "gazflow-plan49-review/v1"
NETWORK = "21bbca5c4da58dc920ce2e00a051ce7deef2d1fd1bafa348f884652a6674ad66"
NOMINATION = "e21134e1bc9481d17f58a1af1b0b4a4f2551ffba0d6297411f5e6ac6a0bee56c"
B14_V1 = "f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512"
HOUR = 3600
STEP = 300
HOURS = 49
CUT = 25 * HOUR
END = HOURS * HOUR
SINKS = {f"sink_{i}" for i in range(1, 30)}
MASS_KG = 1e-6
FLOW_KG_S = 1e-8
BALANCE_KG = 1e-7
COST = {"status": "unavailable", "purchase_eur_per_kg": None, "amount_eur": None,
        "reason": "price_and_supply_provenance_unavailable_at_pressure_anchor"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def finite(value):
    return type(value) in (float, int) and math.isfinite(value)


def digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def reject_constant(value):
    raise ValueError(f"Valeur JSON invalide ({value})")


def load_json(raw):
    def unique(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "Clé JSON dupliquée")
        return result
    return json.loads(raw, object_pairs_hook=unique, parse_constant=reject_constant)


def read_record(path, marker, *, successful_test=False):
    raw = path.read_bytes()
    text = raw.decode()
    rows = list(re.finditer(rf"^(?:test pair40::plan49::\w+ \.\.\. )?{marker} (.+)$", text, re.M))
    require(len(rows) == 1, f"Témoin {marker} absent ou dupliqué dans {path.name}")
    if successful_test:
        terminals = list(re.finditer(r"^test result: (.*)$", text, re.M))
        require(len(terminals) == 1 and terminals[0].start() > rows[0].end()
                and terminals[0][1].startswith("ok. 1 passed; 0 failed; 0 ignored; 0 measured;"),
                f"Journal {path.name} incomplet ou sans succès")
    record = load_json(rows[0][1])
    require(record["protocol"] == PROTOCOL, "Version du témoin inattendue")
    return record, sha256(raw).hexdigest()


def civil_calendar():
    zone = ZoneInfo("Europe/Paris")
    starts = [datetime(2025, 10, day, 6, tzinfo=zone).astimezone(timezone.utc) for day in (25, 26, 27)]
    utc = [time.strftime("%Y-%m-%dT%H:%M:%SZ") for time in starts]
    hours = [(b - a) // timedelta(hours=1) for a, b in zip(starts, starts[1:])]
    require(hours == [25, 24], "Journées civiles différentes du témoin")
    first, second = [datetime(2025, 10, 26, 2, tzinfo=zone, fold=fold).astimezone(timezone.utc) for fold in (0, 1)]
    repeated = [(time - starts[0]) // timedelta(seconds=1) for time in (first, second)]
    require(repeated == [20 * HOUR, 21 * HOUR], "Heure répétée non vérifiable")
    return {"zone": zone.key, "local_cutoff": "06:00", "start_utc": utc[0], "j1_utc": utc[1], "end_utc": utc[2],
            "decision_s": CUT, "hours": hours, "duration_s": END, "knots_s": list(range(0, END + HOUR, HOUR))}


def b14_reference(path):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == B14_V1, "Octets du témoin B14 v1 différents")
    source = json.loads(raw)
    [study] = [row for row in source["studies"] if row["size"] == 40 and row["variant"] == "nominal"]
    require(source["schema_version"] == "gazflow-active-day/v1" and study["network_sha256"] == NETWORK,
            "Témoin nominal B14 du 40 absent")
    return study["conditions"], source["model"]


def b14_baseline(path):
    return b14_reference(path)[0]


def check_inputs(inputs, baseline):
    require(inputs["calendar"] == civil_calendar(), "Calendrier physique absent ou modifié")
    require(inputs["network_sha256"] == NETWORK and digest(inputs["base_conditions_sha256"]), "Réseau ou état de base incompatible")
    require(inputs["source_nomination"] == {"file": "GasLib-40.scn", "sha256": NOMINATION, "fraction": .4,
            "profile": "nominal_linear_hourly_1pct_per_gas_day"}, "Provenance des nominations incompatible")
    require(inputs["anchor"] == {"node": "source_1", "pa_abs": 6_000_000} and inputs["cost"] == COST,
            "Ancre ou déclaration de coût modifiée")
    base_flows = baseline["mass_injection_kg_s"]
    require(baseline["pressure_pa_abs"] == {"source_1": inputs["anchor"]["pa_abs"]}
            and inputs["imposed_injection_kg_s"] == {name: q for name, q in base_flows.items() if q > 0},
            "Frontières d’alimentation différentes du nominal B14")
    require(inputs["command"] == {"station": "compressorStation_4", "configuration": "config_1", "machine": "compressor_4",
            "rpm": {"A": [7000, 7000], "B": [7000, 6500]}, "ramp_end_s": CUT + HOUR}, "Commande de station modifiée")
    stamps = inputs["schedule_sha256"]
    require(stamps.keys() == {"A", "B"} and all(map(digest, stamps.values())) and stamps["A"] != stamps["B"],
            "Les deux programmes de commande doivent être distincts et identifiés")
    rates, masses = inputs["withdrawal_knots_kg_s"], inputs["nominal_kg"]
    require(rates.keys() == masses.keys() == SINKS, "Liste des soutirages différente")
    phase = [h / 25 if h < 25 else (h - 25) / 24 for h in range(HOURS + 1)]
    for sink in sorted(SINKS):
        series, target = rates[sink], masses[sink]
        require(len(series) == HOURS + 1 and len(target) == HOURS and all(finite(q) and q > 0 for q in series),
                f"Consignes incomplètes pour {sink}")
        require(all(abs(q + base_flows[sink] * (1 + .01 * math.sin(math.tau * p))) <= FLOW_KG_S
                    for q, p in zip(series, phase)), f"Profil de nomination modifié pour {sink}")
        require(all(finite(kg) and abs(kg - HOUR * .5 * (a + b)) <= MASS_KG
                    for kg, a, b in zip(target, series, series[1:])), f"Masse de nomination incohérente pour {sink}")


def check_run(name, run, opening, stamps):
    require(run["stamp"]["network_sha256"] == NETWORK and run["stamp"]["boundaries_sha256"] == stamps[name],
            f"{name} : empreinte du calcul différente des entrées")
    prefix = run["prefix"]
    require(prefix["end_s"] == CUT and prefix["steps"] == CUT // STEP and digest(prefix["prefix"])
            and digest(run["trace_sha256"]), f"{name} : passé incomplet")
    require(run["outcome"]["equilibrium"]["is_equilibrium"] is True and not run["failures"],
            f"{name} : équilibre ou contraintes non confirmés")
    require(run["accepted_times_s"] == list(range(STEP, END + STEP, STEP)), f"{name} : grille de pas incomplète")
    coverage = run["balance"]
    require(coverage["requested_end_s"] == coverage["last_accepted_time_s"] == END
            and coverage["accepted_steps"] == END // STEP, f"{name} : bilan interrompu")
    residual = run["residual_kg"]
    closing, boundary = run["final_kg"], run["boundary_kg"]
    require(finite(residual) and abs(residual) <= BALANCE_KG, f"{name} : résidu massique excessif ou absent")
    require(finite(closing) and closing >= opening and finite(boundary)
            and abs(closing - opening - boundary) <= 1e-7 + 1e-10 * opening,
            f"{name} : stock sous le stock initial ou bilan incohérent")
    fuel = run["fuel_samples_s_kg_s"]
    require(len(fuel) == END // STEP + 1 and all(t == i * STEP and finite(q) and q > 0
            for i, (t, q) in enumerate(fuel)), f"{name} : série combustible absente ou incomplète")
    left = sum(q * STEP for _, q in fuel[:-1])
    right = sum(q * STEP for _, q in fuel[1:])
    estimate = run["fuel_kg"]
    require(isinstance(estimate, list) and len(estimate) == 3 and all(finite(given) and abs(given - expected) <= MASS_KG
            for given, expected in zip(estimate, (left, right, .5 * (left + right)))),
            f"{name} : estimations de combustible incohérentes")


def equal_service(inputs, a, b):
    mass_max = flow_max = 0.
    for sink in sorted(SINKS):
        rates = inputs["withdrawal_knots_kg_s"][sink]
        targets = inputs["nominal_kg"][sink]
        masses = [run["measured_kg"][sink] for run in (a, b)]
        flows = [run["withdrawal_kg_s"][sink] for run in (a, b)]
        require(all(len(row) == HOURS for row in masses) and all(len(row) == END // STEP for row in flows),
                f"Série de service incomplète pour {sink}")
        for h, (target, left, right) in enumerate(zip(targets, *masses), start=1):
            require(finite(left) and finite(right), f"Service différent pour {sink}, heure physique {h}")
            mass_max = max(mass_max, abs(left - target), abs(right - target), abs(left - right))
            require(mass_max <= MASS_KG,
                    f"Service différent pour {sink}, heure physique {h}")
        for i, (t, left, right) in enumerate(zip(a["accepted_times_s"], *flows)):
            hour, elapsed = divmod(i * STEP, HOUR)
            ratio = (elapsed + STEP) / HOUR
            target = rates[hour] + ratio * (rates[hour + 1] - rates[hour])
            require(finite(left) and finite(right) and min(left, right) > 0, f"Débit différent pour {sink} à {t} s")
            flow_max = max(flow_max, abs(left - target), abs(right - target), abs(left - right))
            require(flow_max <= FLOW_KG_S,
                    f"Débit différent pour {sink} à {t} s")
    return mass_max, flow_max


def plan_export(inputs, proof, mass_max, flow_max):
    a, b = proof["A"], proof["B"]
    fields = ("trace_sha256", "final_kg", "boundary_kg", "residual_kg", "fuel_kg")
    return {
        "schema_version": PLAN_EXPORT, "status": "checked", "scope": "gazlib40_r11_service_massique",
        "network_sha256": inputs["network_sha256"], "nomination_sha256": inputs["source_nomination"]["sha256"],
        "initial_sha256": proof["initial_sha256"], "prefix": a["prefix"], "command": inputs["command"],
        "calendar": {key: value for key, value in inputs["calendar"].items() if key != "knots_s"},
        "service": {"clients": len(SINKS), "client_hours": len(SINKS) * HOURS,
                    "client_instants": len(SINKS) * (END // STEP),
                    "requested_kg": math.fsum(kg for cells in inputs["nominal_kg"].values() for kg in cells),
                    "max_mass_error_kg": mass_max, "max_flow_error_kg_s": flow_max},
        "opening_kg": proof["opening_kg"], "stock_delta_kg": b["final_kg"] - a["final_kg"],
        "runs": {name: {**{field: run[field] for field in fields}, "schedule_sha256": inputs["schedule_sha256"][name],
                        "accepted_steps": len(run["accepted_times_s"])} for name, run in (("A", a), ("B", b))},
        "cost": inputs["cost"],
    }


def verify(frozen, first, second, baseline, *, for_plan=False):
    inputs = frozen["inputs"]
    check_inputs(inputs, baseline)
    require(first == second, "Les deux journaux de calcul divergent")
    proof = first["evidence"]
    if first["checks"] == "refused":
        require(proof.get("inputs", inputs) == inputs and isinstance(first["reason"], str) and first["reason"],
                "Motif de refus absent ou entrées changées")
        return {"status": "refused", "reason": first["reason"], "cost": COST,
                "failures": {name: proof.get(name, {}).get("failures") for name in ("A", "B")}}
    require(first["checks"] == "complete" and first["reason"] is None and proof["inputs"] == inputs,
            "Calcul incomplet ou entrées différentes du dossier gelé")
    a, b = proof["A"], proof["B"]
    opening = proof["opening_kg"]
    require(finite(opening) and opening > 0 and digest(proof["initial_sha256"]), "État initial commun absent")
    for name, run in (("A", a), ("B", b)):
        check_run(name, run, opening, inputs["schedule_sha256"])
        require(run["measured_kg"].keys() == run["withdrawal_kg_s"].keys() == SINKS, f"{name} : clients manquants ou supplémentaires")
    require(a["prefix"] == b["prefix"] and a["trace_sha256"] != b["trace_sha256"], "Passé modifié ou traces identiques")
    mass_max, flow_max = equal_service(inputs, a, b)
    if for_plan:
        return plan_export(inputs, proof, mass_max, flow_max)
    return {"status": "checked", "scope": "gazlib40_r11_service_massique", "cost": COST,
            "hours": HOURS, "client_hours": len(SINKS) * HOURS, "client_instants": len(SINKS) * (END // STEP),
            "fuel_methods": ["rectangles_gauche", "rectangles_droite", "trapezes"],
            "closing_stock_kg": {name: run["final_kg"] for name, run in (("A", a), ("B", b))},
            "fuel_estimates_kg": {name: run["fuel_kg"] for name, run in (("A", a), ("B", b))}}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--b14", type=Path, required=True, help="fichier intact de consignes B14 v1")
    parser.add_argument("--export-plan", type=Path, help="écrire un nouveau rapport pour le plan de transport")
    for name in ("entrees", "premier", "second"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args(argv)
    try:
        require(not args.premier.samefile(args.second), "Deux journaux de processus distincts sont requis")
        files = (args.entrees, args.premier, args.second)
        records, seals = zip(*(read_record(file, marker) for file, marker in zip(files, ("PLAN49-INPUT", "PLAN49-RUN", "PLAN49-RUN"))))
        report = verify(*records, b14_baseline(args.b14), for_plan=args.export_plan is not None)
        report["b14_sha256"] = B14_V1
        report["journals_sha256"] = dict(zip(("inputs", "first", "second"), seals))
        body = json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False) + "\n"
        if args.export_plan and report["status"] == "checked":
            data = body.encode("utf-8")
            with args.export_plan.open("xb") as stream:
                stream.write(data)
            print(f"SHA-256 du rapport à transmettre séparément : {sha256(data).hexdigest()}", file=sys.stderr)
        print(body, end="")
        return int(report["status"] == "refused")
    except (OSError, ValueError, TypeError, KeyError) as error:
        parser.exit(2, f"Preuve 49 h invalide ({error})\n")


if __name__ == "__main__":
    raise SystemExit(main())
