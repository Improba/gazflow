"""Relit les deux passages GasLib-40 et intègre la demande nominale B14."""
import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re
import sys

NOMINAL_SHA = "f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512"
SHA = re.compile(r"[0-9a-f]{64}")
ROW = re.compile(r"^(?:test pair40::compare_days \.\.\. )?B14-PAIR40 (\{.*\})$", re.M)
TERMINAL = re.compile(r"^test result: (ok|FAILED)\. ([01]) passed; ([01]) failed; 0 ignored; 0 measured;", re.M)
FLOW_REASON = re.compile(r"(débits différents pour \w+ à \d+ s) \((\S+) et (\S+) kg/s\)")
HOUR = 3600
STEP = 300
DAY = 24 * HOUR
CUT = 12 * HOUR
GRID = list(range(STEP, DAY + 1, STEP))
MASS = 1e-6
FLOW = 1e-8
RESIDUAL = 1e-7
CLIENTS = {f"sink_{n}" for n in range(1, 30)}
COVERAGE_KEYS = ("node_pressure_pa_abs", "element_inlet_flow_kg_s", "pipe_pressure_pa_abs",
                 "pipe_flow_kg_s", "pipe_outlet_flow_kg_s", "linepack_kg")
STATION = "compressorStation_4"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def number(value):
    return type(value) in (float, int) and isfinite(value)


def hash_ok(value):
    return isinstance(value, str) and SHA.fullmatch(value) is not None


def load(raw):
    def unique(pairs):
        value = dict(pairs)
        require(len(value) == len(pairs), "Clé JSON dupliquée.")
        return value

    def reject_constant(_):
        raise ValueError("Nombre JSON non fini.")

    return json.loads(raw, object_pairs_hook=unique, parse_constant=reject_constant)


def nominal(path):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == NOMINAL_SHA, "Empreinte du fichier nominal B14 différente.")
    pack = load(raw)
    require(pack["schema_version"] == "gazflow-active-day/v1" and pack["duration_s"] == DAY,
            "Schéma ou durée du fichier B14 incompatible.")
    matches = [row for row in pack["studies"] if row["size"] == 40 and row["variant"] == "nominal"]
    require(len(matches) == 1, "Cas nominal GasLib-40 absent ou dupliqué.")
    study = matches[0]
    profiles = study["boundary_profiles"]["mass_injection_kg_s"]
    require(set(profiles) == CLIENTS, "Les 29 profils nominaux attendus manquent.")
    expected, expected_flows = {}, {}
    for client, profile in profiles.items():
        points = profile["points"]
        rates = [item["value"] for item in points]
        require(profile["interpolation"] == "linear"
                and [item["time_s"] for item in points] == list(range(0, DAY + 1, HOUR))
                and all(number(rate) and rate < 0 for rate in rates), f"Profil nominal invalide pour {client}.")
        expected[client] = [-HOUR * (left + right) / 2 for left, right in zip(rates, rates[1:])]
        expected_flows[client] = [-(left + (right - left) * offset / HOUR)
                                  for left, right in zip(rates, rates[1:])
                                  for offset in range(STEP, HOUR + 1, STEP)]
    require(hash_ok(study["network_sha256"]), "Empreinte du réseau nominal absente.")
    return expected, expected_flows, study["network_sha256"], pack["model"]


def read_log(path):
    raw = path.read_bytes()
    text = raw.decode("utf-8")
    rows = list(ROW.finditer(text))
    terminals = list(TERMINAL.finditer(text))
    require(len(rows) == len(terminals) == 1 and rows[0].end() < terminals[0].start()
            and text.count("B14-PAIR40 ") == 1, f"Journal {path.name} incomplet ou ambigu.")
    ending = terminals[0].groups()
    require(ending in (("ok", "1", "0"), ("FAILED", "0", "1")), f"Terminal de {path.name} incohérent.")
    return load(rows[0][1]), ending[0] == "ok", sha256(raw).hexdigest()


def service(expected, measured_a, measured_b):
    require(set(measured_a) == set(measured_b) == set(expected), "Liste des clients incohérente.")
    maxima = {"A_kg": 0.0, "B_kg": 0.0, "A_B_kg": 0.0}
    reason = None
    checked = 0
    for client in sorted(expected):
        left, right = measured_a[client], measured_b[client]
        require(len(left) == len(right) == len(expected[client]) == 24, f"Heures manquantes pour {client}.")
        for hour, (target, a, b) in enumerate(zip(expected[client], left, right), 1):
            if a is None or b is None:
                reason = reason or f"masse absente pour {client} à {hour} h"
                continue
            require(number(a) and number(b), f"Masse non numérique pour {client} à {hour} h.")
            checked += 1
            errors = abs(a - target), abs(b - target), abs(a - b)
            for key, error in zip(maxima, errors):
                maxima[key] = max(maxima[key], error)
            if max(errors) > MASS:
                reason = reason or f"service différent pour {client} à {hour} h"
    return reason, checked, maxima


def end_flows(expected, day_a, day_b):
    grid_a, grid_b = (day["accepted_times_s"] for day in (day_a, day_b))
    flow_a, flow_b = (day["withdrawal_kg_s"] for day in (day_a, day_b))
    require(all(number(time) for grid in (grid_a, grid_b) for time in grid)
            and all(value is None or number(value) for flows in (flow_a, flow_b)
                    for series in flows.values() for value in series), "Débits ou instants de fin de pas invalides.")
    maxima = {"A_kg_s": None, "B_kg_s": None, "A_B_kg_s": None}
    if grid_a != GRID or grid_b != GRID:
        return "les deux séries de débits doivent couvrir les 288 fins de pas de 300 s", 0, maxima
    if set(flow_a) != set(flow_b) or set(flow_a) != set(expected):
        return "liste des clients des débits", 0, maxima
    reason = None
    checked = 0
    for client in sorted(expected):
        if len(flow_a[client]) != len(GRID) or len(flow_b[client]) != len(GRID):
            reason = reason or f"série de débits incomplète pour {client}"
            continue
        for time, target, a, b in zip(GRID, expected[client], flow_a[client], flow_b[client], strict=True):
            if a is None or b is None:
                reason = reason or f"débit absent pour {client} à {time} s"
                continue
            checked += 1
            errors = abs(a - target), abs(b - target), abs(a - b)
            for key, error in zip(maxima, errors):
                maxima[key] = error if maxima[key] is None else max(maxima[key], error)
            if a <= 0 or b <= 0 or errors[2] > FLOW:
                reason = reason or f"débits différents pour {client} à {time} s ({a} et {b} kg/s)"
            elif max(errors[:2]) > FLOW:
                reason = reason or f"débit hors consigne nominale pour {client} à {time} s"
    return reason, checked, maxima


def fuel(day):
    raw = day["fuel_samples_s_kg_s"]
    require(raw and raw[0][0] == 0, "Le débit de combustible à t = 0 manque.")
    left = right = 0.0
    t0, q0 = raw[0]
    complete_rates = number(q0) and q0 > 0
    times = [t0]
    for t1, q1 in raw[1:]:
        require(number(t1) and t0 < t1 <= min(t0 + STEP, DAY), "Chronologie du combustible incompatible.")
        complete_rates = complete_rates and number(q1) and q1 > 0
        if complete_rates:
            left += (t1 - t0) * q0
            right += (t1 - t0) * q1
        times.append(t1)
        t0, q0 = t1, q1
    value = [left, right, 0.5 * (left + right)] if complete_rates and t0 == DAY else None
    published = day["fuel_kg"]
    require(published == value, "Les trois estimations de combustible ne correspondent pas aux débits.")
    require(value is None or all(number(item) and item > 0 for item in value), "Combustible intégral invalide.")
    return value, times


def check_day(day, opening, network, model):
    stamp = day["stamp"]
    require(stamp["network_sha256"] == network and hash_ok(stamp["boundaries_sha256"])
            and stamp["model_options"] == model["model_options"] and stamp["solver_options"] == model["solver_options"]
            and stamp["eos_evaluation"] == "direct", "Réseau ou modèle du passage différent.")
    prefix = day["prefix"]
    require(hash_ok(prefix["prefix"]) and hash_ok(day["trace_sha256"])
            and type(prefix["steps"]) is int and prefix["steps"] >= 0
            and number(prefix["end_s"]) and 0 <= prefix["end_s"] <= CUT, "Empreintes ou couverture de préfixe invalides.")
    balance = day["balance"]
    steps = balance["accepted_steps"]
    require(type(steps) is int and steps >= 0 and balance["requested_end_s"] == DAY
            and balance["initial_time_s"] == 0 and prefix["steps"] <= steps
            and len(day["accepted_times_s"]) == steps, "Compteurs du bilan incohérents.")
    failures = day["failures"]
    require(isinstance(failures, dict) and all(number(t) and 0 <= t <= DAY for t in failures.values()),
            "Liste des refus inexploitable.")
    flow = day["max_flow_error_kg_s"]
    require(number(flow) and flow >= 0, "Erreur de débit publiée inexploitable.")
    measured = day["measured_kg"]
    require(type(day["covered_slots"]) is int and day["covered_slots"] ==
            sum(mass is not None for samples in measured.values() for mass in samples), "Couverture horaire déclarée incohérente.")
    values, times = fuel(day)
    if failures:
        return values, times
    require(steps >= len(GRID) and balance["last_accepted_time_s"] == DAY
            and day["outcome"]["equilibrium"]["is_equilibrium"] is True
            and times[1:] == day["accepted_times_s"] and times[-1] == DAY and flow <= FLOW,
            "Journée, équilibre ou débit hors critère sans refus.")
    before_cut = [time for time in times[1:] if time <= CUT]
    require(len(before_cut) == prefix["steps"] and before_cut[-1] == prefix["end_s"], "Couverture réelle du préfixe différente.")
    require(all(balance["accepted"][field]["coverage"]["complete"] == steps for field in COVERAGE_KEYS)
            and balance["residual"]["coverage"]["complete"] == steps, "Couverture physique incomplète sans refus.")
    initial_stock = balance["initial"]["linepack_kg"]
    require(initial_stock["min"]["value"] == initial_stock["max"]["value"] == opening,
            "Le stock initial de l’essai diffère du départ commun.")
    limits = balance["stations"][STATION]["margins"]
    require(limits and all(limit["observed_steps"] == steps and limit["violated_steps"] == 0
                           and number(limit["min_si"]) for limit in limits), "Limites CS4 non observées ou violées.")
    for key, (margin, time) in day["margins"].items():
        tolerance = 1 if key.endswith("_pa") else 1e-6
        require(numbers_margin(margin, time, tolerance), f"Marge {key} hors critère sans refus.")
    residual, signed, absolute = day["residual_kg"], balance["residual"]["signed_kg"], balance["residual"]["absolute_kg"]
    require(all(map(number, (residual, signed, absolute))) and abs(residual) <= RESIDUAL
            and abs(residual - signed) <= 1e-12 and absolute >= abs(signed), "Résidu de masse incohérent sans refus.")
    close, net = day["final_kg"], day["boundary_kg"]
    require(number(close) and number(net) and abs(close - opening - net) <= 1e-7 + 1e-10 * opening,
            "Fermeture de stock hors critère sans refus.")
    require(close >= opening and values is not None, "Vidange ou combustible manquant sans refus.")
    return values, times


def numbers_margin(margin, time, tolerance):
    return number(margin) and number(time) and margin >= -tolerance and 0 <= time <= DAY


def matching_reason(reported, expected):
    if reported == expected:
        return True
    left = FLOW_REASON.fullmatch(reported or "")
    right = FLOW_REASON.fullmatch(expected or "")
    return bool(left and right and left[1] == right[1] and [float(left[i]) for i in (2, 3)]
                == [float(right[i]) for i in (2, 3)])


def decide(evidence, expected, expected_flows, network, model):
    if "setup_error" in evidence:
        require(set(evidence) == {"setup_error"} and isinstance(evidence["setup_error"], str)
                and evidence["setup_error"].strip(), "Motif de préparation manquant.")
        return None, evidence["setup_error"], {}
    require(evidence["protocol"] == "b14-pair40/v1" and evidence["cut_s"] == CUT and evidence["ramp_end_s"] == CUT + HOUR
            and evidence["rpm"] == {"A": [7000, 7000], "B": [7000, 6500]}
            and evidence["fuel_methods"] == ["left", "right", "trapezoid"]
            and hash_ok(evidence["initial_sha256"]), "Protocole paire 40 incompatible.")
    opening = evidence["opening_kg"]
    require(number(opening) and opening > 0, "Stock initial absent ou invalide.")
    logged = evidence["nominal_kg"]
    require(set(logged) == set(expected) and all(len(logged[key]) == 24 and
            all(number(a) and abs(a - b) <= MASS for a, b in zip(logged[key], expected[key])) for key in expected),
            "Les cibles du test divergent de la demande indépendante B14.")
    a, b = evidence["A"], evidence["B"]
    fuels = {key: check_day(value, opening, network, model)[0] for key, value in (("A", a), ("B", b))}
    service_reason, checked, maxima = service(expected, a["measured_kg"], b["measured_kg"])
    flows_reason, flows_checked, flows_maxima = end_flows(expected_flows, a, b)
    metrics = {"points_service_verifies": checked, "ecarts_max": maxima, "premier_ecart_service": service_reason,
               "points_debit_verifies": flows_checked, "ecarts_max_debit_kg_s": flows_maxima,
               "premier_ecart_debit": flows_reason,
               "stock_initial_kg": opening, "stocks_finaux_kg": {"A": a["final_kg"], "B": b["final_kg"]},
               "max_debit_kg_s": {"A": a["max_flow_error_kg_s"], "B": b["max_flow_error_kg_s"]},
               "premiers_refus": {"A": a["failures"], "B": b["failures"]}, "combustible_kg": fuels,
               "prefixes": {"A": a["prefix"], "B": b["prefix"]}}
    if a["prefix"] != b["prefix"] or a["prefix"]["steps"] < 144 or a["prefix"]["end_s"] != CUT:
        return None, "préfixes différents ou incomplets à 12 h", metrics
    if a["stamp"] == b["stamp"] or a["trace_sha256"] == b["trace_sha256"]:
        return None, "commandes ou traces identiques", metrics
    require(a["stamp"]["boundaries_sha256"] != b["stamp"]["boundaries_sha256"]
            and {k: v for k, v in a["stamp"].items() if k != "boundaries_sha256"}
            == {k: v for k, v in b["stamp"].items() if k != "boundaries_sha256"},
            "Les configurations diffèrent en dehors des frontières.")
    if a["failures"] or b["failures"]:
        return None, "refus dans A.failures ou B.failures", metrics
    require([row for row in a["fuel_samples_s_kg_s"] if row[0] <= CUT] ==
            [row for row in b["fuel_samples_s_kg_s"] if row[0] <= CUT],
            "Les débits de combustible du préfixe diffèrent malgré le même sceau.")
    if service_reason:
        return None, service_reason, metrics
    if flows_reason:
        return None, flows_reason, metrics
    if max(fuels["A"]) < min(fuels["B"]):
        winner, loser = "A", "B"
    elif max(fuels["B"]) < min(fuels["A"]):
        winner, loser = "B", "A"
    else:
        return None, "estimations du combustible non séparées", metrics
    if evidence[winner]["final_kg"] < evidence[loser]["final_kg"]:
        return None, "stock final moindre avec moins de combustible", metrics
    return winner, None, metrics


def review(first_path, second_path, nominal_path):
    expected, expected_flows, network, model = nominal(nominal_path)
    first, first_ok, first_sha = read_log(first_path)
    second, second_ok, second_sha = read_log(second_path)
    require(first["replay"] == "pending" and first["preferred"] is None and first["replay_error"] is None,
            "Le premier journal ne représente pas un passage initial.")
    require(first["evidence"] == second["evidence"] and second["replay"] == "matched"
            and second["replay_error"] is None, "Les deux passages ne concordent pas.")
    winner, reason, metrics = decide(second["evidence"], expected, expected_flows, network, model)
    require(first["reason"] == second["reason"] and matching_reason(second["reason"], reason)
            and second["preferred"] == winner,
            f"Verdict journalisé différent de la relecture. Motif relu {reason!r}.")
    require(first_ok is second_ok is (winner is not None),
            "Codes terminaux des tests incompatibles avec le verdict relu.")
    return {"statut": "préférence vérifiée" if winner else "classement ouvert", "préférence": winner, "motif": reason,
            "grille_service": [len(expected), 24], "demande_intégrée_kg": sum(map(sum, expected.values())),
            "grille_debit": [len(expected_flows), len(GRID)],
            "nominal_sha256": NOMINAL_SHA, "journaux_sha256": {"premier": first_sha, "second": second_sha},
            "rejeu_concordant": True, **metrics}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("--nominal", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        report = review(args.first, args.second, args.nominal)
    except (OSError, KeyError, TypeError, IndexError, ValueError, OverflowError) as error:
        print(json.dumps({"statut": "preuve inexploitable", "motif": str(error)}, ensure_ascii=False))
        return 2
    print(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False))
    return 0 if report["préférence"] is not None else 1


if __name__ == "__main__":
    sys.exit(main())
