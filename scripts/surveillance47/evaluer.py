#!/usr/bin/env python3
"""Rejouer les 35 entrées R14 et mesurer le signal secondaire de comptage."""

import argparse
from collections import Counter
from copy import deepcopy
from fractions import Fraction
import hashlib
import json
from math import isclose
from pathlib import Path
import shutil
import subprocess
import sys

TEST_DOCS = Path(__file__).resolve().parents[2] / "docs/testing"
sys.path.insert(0, str(TEST_DOCS / "surveillance46"))
from auditer import (MINUTE, GRACE, SCHEMA, TARGET_FAULTS, campaign, campaign_scenarios,
                     finite_number, require)

FIELD = "meter_discrepancies"
PORTS = {"up": ("entry", "middle"), "down": ("middle", "exit")}
STOCKS = {"up": "stock_up", "down": "stock_down"}
GUARD = Fraction(3, 10)
LOCAL_BOUND = Fraction(1, 15)
TOTAL_BOUND = Fraction(1, 12)
FAULT_MINUTES = range(15, 18)


def replay(binary, source, out):
    journal = out / (source.stem + ".sqlite")
    require(not journal.exists(), f"journal déjà présent pour {source.stem}")

    def invoke(*args):
        return json.loads(subprocess.check_output([binary, "replay-shift", source, journal, *args]))

    prefix, result, repeat = invoke("24"), invoke(), invoke()
    count = len(json.loads(source.read_text())["actions"])
    identity = hashlib.sha256(source.read_bytes()).hexdigest()
    for report, committed, restored in ((prefix, 24, 0), (result, count, 24), (repeat, count, count)):
        complete = committed == count
        require((report["schema"], report["input_sha256"], report["committed_actions"],
                 report["restored_actions"], report["cycles"], len(report["receipts"]),
                 report["schedule_complete"], report["pending_acknowledgements"]) == (
                     SCHEMA, identity, committed, restored, 20 if complete else 12,
                     20 if complete else 12, complete, int(not complete)),
                f"état de reprise incohérent pour {source.stem}")
    require(prefix["receipts"] == result["receipts"][:12]
            and repeat == dict(result, restored_actions=count),
            f"reçus modifiés à la reprise pour {source.stem}")
    (out / (source.stem + ".result.json")).write_text(json.dumps(result, allow_nan=False))
    return result


def compare_reference(result, reference, name):
    def previous_fields(report):
        retained = {k: v for k, v in report.items() if k != "head_sha256"}
        retained["receipts"] = [{k: v for k, v in row.items() if k not in (FIELD, "record_sha256")}
                                for row in report["receipts"]]
        return retained

    require(previous_fields(result) == previous_fields(reference), f"reçu historique modifié pour {name}")


def recorded_samples(request):
    """Use each synthetic event at its own cutoff, including its declared window."""
    first = request["first_utc_ms"]
    samples = {}
    for event in request["archive"]["events"]:
        when = event["measured_utc_ms"]
        if when % MINUTE != first % MINUTE or event["received_utc_ms"] > when + GRACE:
            continue
        key = ((when - first) // MINUTE, event["sensor"])
        if key not in samples or samples[key]["revision"] < event["revision"]:
            samples[key] = event
    return samples


def measured_intervals(request, rows):
    """Recompute the two local balances and global balance from synthetic observations."""
    samples = recorded_samples(request)
    sensors = {item["id"] for item in request["archive"]["sensors"]}
    first = request["first_utc_ms"]

    def read(minute, sensor, flow):
        event = samples.get((minute, sensor))
        window = first + (minute - 1) * MINUTE if flow else None
        if event and event["quality"] == "good" and event.get("window_start_utc_ms") == window:
            if event["value"] is not None:
                return Fraction(str(event["value"]))
        return None

    ticks = [action["utc_ms"] for action in request["actions"] if action["kind"] == "tick"]
    require(len(ticks) == len(rows), "nombre de clôtures incohérent")
    require(not {"backup_up", "backup_down"}.intersection(sensors), "stocks du banc inattendus")
    readings = []
    for m, row in enumerate(rows):
        issuance = first + m * MINUTE
        require(row["issued_utc_ms"] == issuance and row["assessment"]["utc_ms"] == issuance,
                "chronologie de clôture incohérente")
        require(row["received_utc_ms"] >= issuance + GRACE, "réception avant échéance")
        flows = {port: read(m, port, True) for port in ("entry", "middle", "exit", "check_exit", "custody")}
        stock = {zone: read(m, name, False) for zone, name in STOCKS.items()}
        terminal = flows["exit"] if flows["exit"] is not None else flows["check_exit"]
        witnesses = [value for port, value in flows.items()
                     if port in ("exit", "check_exit", "custody") and value is not None]
        if "buffer_mass" in sensors:
            buffer_samples = (read(m, "buffer_use", True), read(m, "buffer_mass", False),
                              read(m - 1, "buffer_mass", False))
            witness = all(value is not None for value in buffer_samples)
            if witness:
                used, end, start = buffer_samples
                witness = min(end, start) >= 0 and all(
                    abs(value - used - (end - start) / 60) <= LOCAL_BOUND + Fraction(1, 10**12)
                    for value in witnesses)
        else:
            witness = (flows["custody"] is not None if "custody" in sensors
                       else flows["exit"] is not None and flows["check_exit"] is not None)
        close_terminals = len(witnesses) > 0 and max(witnesses) - min(witnesses) <= Fraction(1, 20)
        checked = row.get("register_checks", {})
        values = (flows["entry"], flows["middle"], terminal, *stock.values())
        valid = (ticks[m] <= issuance + MINUTE and witness and close_terminals
                 and "conflict" not in checked.values()
                 and all(value is not None and value >= 0 for value in values))
        readings.append((valid, (*values[:3], stock)))

    intervals = [None]
    for (prev_valid, previous), (current_valid, current) in zip(readings, readings[1:]):
        if not (prev_valid and current_valid):
            intervals.append(None)
            continue
        entry, middle, exit_flow, stock = current
        changes = {zone: (value - previous[3][zone]) / 60 for zone, value in stock.items()}
        residuals = {"up": entry - middle - changes["up"],
                     "down": middle - exit_flow - changes["down"]}
        global_deficit = entry - exit_flow - sum(changes.values())
        intervals.append(residuals if (global_deficit - TOTAL_BOUND > GUARD and all(
            value + LOCAL_BOUND >= 0 for value in residuals.values())) else None)
    return intervals


def check_discrepancies(request, rows, name):
    intervals = measured_intervals(request, rows)
    for m, row in enumerate(rows):
        actual = row.get(FIELD, {})
        expected = {}
        if m >= 2 and intervals[m - 1] is not None and intervals[m] is not None:
            current_checks = row.get("register_checks", {})
            past_checks = rows[m - 1].get("register_checks", {})
            for zone in row["assessment"]["unobservable_sections"]:
                if (min(intervals[m][zone], intervals[m - 1][zone]) - LOCAL_BOUND > GUARD
                    and any("unavailable" in (current_checks.get(p), past_checks.get(p))
                            for p in PORTS[zone])):
                    expected[zone] = intervals[m][zone]
        where = f"{name} / clôture {m}"
        require(type(actual) is dict and set(actual) == set(expected)
                and (FIELD in row) == bool(expected),
                f"{where}, écarts attendus {sorted(expected)} et reçus {sorted(actual)}")
        for zone, residual in expected.items():
            require(zone not in row["assessment"]["balances"], f"{where}, bilan observable pour {zone}")
            signal = actual[zone]
            require(set(signal) == {"residual_kg_s", "half_width_kg_s"}, f"{where}, signal inattendu")
            value = finite_number(signal["residual_kg_s"])
            bound = finite_number(signal["half_width_kg_s"])
            require(value - bound > float(GUARD) and isclose(value, residual, rel_tol=0, abs_tol=1e-12)
                    and isclose(bound, LOCAL_BOUND, rel_tol=0, abs_tol=1e-12), f"{where}, valeur incohérente")


def first_reception(rows, matches, start, end):
    if not matches:
        return None
    first = rows[matches[0]]
    received = first["received_utc_ms"]
    closed = rows[start]["issued_utc_ms"]
    return {"minute": matches[0], "recu_utc_ms": received,
            "depuis_debut_ms": received - closed + MINUTE,
            "depuis_premiere_cloture_ms": received - closed,
            "avant_ou_a_la_fin": received <= rows[end]["issued_utc_ms"]}


def score(rows, windows):
    alarms = {}
    discrepancies = {}
    for m, row in enumerate(rows):
        for alarm in row["assessment"]["alarms"]:
            if alarm["kind"] == "simulated_loss":
                alarms[m] = alarm["location"]["resolved"]
        if FIELD in row:
            discrepancies[m] = row[FIELD]
    negatives = set(range(1, len(rows)))
    outcomes = []
    for start, end, zone in windows:
        minutes = range(start, end + 1)
        negatives.difference_update(minutes)
        alarm_minutes = [m for m in minutes if m in alarms]
        matching = [m for m in minutes if zone in discrepancies.get(m, {})]
        other = [m for m in minutes if set(discrepancies.get(m, {})).difference((zone,))]
        first_alarm = first_reception(rows, alarm_minutes, start, end)
        if first_alarm is not None:
            first_alarm["troncon_resolu"] = alarms[alarm_minutes[0]]
        outcomes.append({"troncon": zone, "premiere_cloture": start, "derniere_cloture": end,
                         "premiere_alarme": first_alarm,
                         "premier_ecart": first_reception(rows, matching, start, end),
                         "clotures_ecart": matching, "clotures_ecart_autre_troncon": other})
    return {"episodes": outcomes,
            "minutes_hors_perte_hors_amorcage": len(negatives),
            "alarmes_hors_perte": sorted(alarms.keys() & negatives),
            "ecarts_hors_perte": {m: sorted(discrepancies[m]) for m in sorted(discrepancies.keys() & negatives)},
            "ecarts_total_minutes_troncons": sum(map(len, discrepancies.values())),
            "amorcage": {"alarme": 0 in alarms, "ecarts": sorted(discrepancies.get(0, {}))}}


def counts(delays):
    return dict(sorted(Counter(delays).items()))


def totals(cases):
    episodes = [item for case in cases for item in case["episodes"]]
    alarms = [item["premiere_alarme"] for item in episodes if item["premiere_alarme"] is not None]
    signals = [item["premier_ecart"] for item in episodes if item["premier_ecart"] is not None]
    missed_with_signal = [item for item in episodes if item["premiere_alarme"] is None
                          and item["premier_ecart"] is not None]
    negatives = sum(item["minutes_hors_perte_hors_amorcage"] for item in cases)
    true_sections = sum(len(item["clotures_ecart"]) for item in episodes)
    total_sections = sum(item["ecarts_total_minutes_troncons"] for item in cases)
    return {
        "essais": len(cases), "episodes": len(episodes), "episodes_alarme": len(alarms),
        "episodes_alarme_correctement_localisee": sum(
            item["premiere_alarme"] is not None
            and item["premiere_alarme"]["troncon_resolu"] == item["troncon"] for item in episodes),
        "episodes_alarme_ambigue": sum(item["troncon_resolu"] is None for item in alarms),
        "episodes_ecart_sans_alarme": len(missed_with_signal),
        "episodes_ecart_avec_alarme": len(signals) - len(missed_with_signal),
        "episodes_sans_alarme_ni_ecart_sur_troncon": len(episodes) - len(alarms) - len(missed_with_signal),
        "episodes_ecart_autre_troncon": sum(bool(item["clotures_ecart_autre_troncon"]) for item in episodes),
        "ecarts_clotures_autre_troncon_dans_perte": sum(
            len(item["clotures_ecart_autre_troncon"]) for item in episodes),
        "minutes_hors_perte_hors_amorcage": negatives,
        "minutes_troncons_hors_perte_hors_amorcage": 2 * negatives,
        "alarmes_minutes_hors_perte": sum(len(item["alarmes_hors_perte"]) for item in cases),
        "ecarts_minutes_hors_perte": sum(len(item["ecarts_hors_perte"]) for item in cases),
        "ecarts_minutes_troncons_hors_perte": sum(len(zones) for item in cases
                                                   for zones in item["ecarts_hors_perte"].values()),
        "ecarts_minutes_troncons_sur_perte": true_sections,
        "ecarts_minutes_troncons_total": total_sections,
        "precision_ecarts_minutes_troncons": true_sections / total_sections if total_sections else None,
        "alarmes_delais_depuis_debut_ms": counts(item["depuis_debut_ms"] for item in alarms),
        "alarmes_delais_depuis_premiere_cloture_ms": counts(item["depuis_premiere_cloture_ms"] for item in alarms),
        "alarmes_avant_ou_a_la_fin": sum(item["avant_ou_a_la_fin"] for item in alarms),
        "ecarts_delais_depuis_debut_ms": counts(item["depuis_debut_ms"] for item in signals),
        "ecarts_delais_depuis_premiere_cloture_ms": counts(item["depuis_premiere_cloture_ms"] for item in signals),
        "ecarts_avant_ou_a_la_fin": sum(item["avant_ou_a_la_fin"] for item in signals),
    }


def complementary(reference, out, binary):
    out.mkdir()
    shared = json.loads((reference / "0-shared-registers.json").read_text())
    clean = json.loads((reference / "0-outage-registers.json").read_text())
    # The entry fault leaves the middle and exit flows and registers physically correct.
    entry_fault = json.loads((reference / "0-entry-registers.json").read_text())
    first = shared["first_utc_ms"]

    def cut_middle(request):
        request["archive"]["events"] = [event for event in request["archive"]["events"] if not (
            event["sensor"] == "total_middle" and (event["measured_utc_ms"] - first) // MINUTE in FAULT_MINUTES)]
        return request

    shared = cut_middle(shared)
    redistributed = cut_middle(clean)
    isolated = deepcopy(shared)
    exit_sensors = {"exit", "check_exit", "custody", "buffer_use", "total_exit"}
    correct = {event["id"]: event["value"] for event in entry_fault["archive"]["events"]
               if event["sensor"] in exit_sensors}
    for event in redistributed["archive"]["events"]:
        m = (event["measured_utc_ms"] - first) // MINUTE
        if m in FAULT_MINUTES and event["sensor"] == "middle":
            event["value"] -= 0.9
    for event in isolated["archive"]["events"]:
        m = (event["measured_utc_ms"] - first) // MINUTE
        if event["sensor"] in exit_sensors and m >= 16:
            # Keep the one-minute lost 54 kg offset on later cumulative endpoints.
            event["value"] = correct[event["id"]] - (54 if event["sensor"] == "total_exit" else 0)

    results = {}
    for name, request, expected in (("cause-commune", shared, {16: ["down"], 17: ["down"]}),
                                    ("redistribution", redistributed, {}), ("ecart-isole", isolated, {})):
        source = out / f"{name}.json"
        source.write_text(json.dumps(request, allow_nan=False))
        rows = replay(binary, source, out)["receipts"]
        check_discrepancies(request, rows, name)
        overlap = {m: sorted(rows[m][FIELD]) for m in FAULT_MINUTES if FIELD in rows[m]}
        require(overlap == expected, f"{name}, écarts dans le défaut {overlap}, attendus {expected}")
        results[name] = {"clotures_defaut": list(FAULT_MINUTES), "ecarts_dans_defaut": overlap,
                         "alarmes_dans_defaut": [m for m in FAULT_MINUTES if rows[m]["verdict"] in ("alarm", "ambiguous")],
                         "details_ecarts": {m: rows[m][FIELD] for m in overlap}}
    return results


def evaluate(reference, out, binary):
    cases = campaign_scenarios()
    require({path.name.removesuffix(".result.json") for path in reference.glob("*.result.json")} == set(cases),
            "les 35 reçus de référence sont requis")
    out.mkdir()
    receipts = out / "essais"
    receipts.mkdir()
    outcomes = {}
    for name, (_, _, windows) in sorted(cases.items()):
        source = shutil.copyfile(reference / f"{name}.json", receipts / f"{name}.json")
        result = replay(binary, source, receipts)
        compare_reference(result, json.loads((reference / f"{name}.result.json").read_text()), name)
        request = json.loads(source.read_text())
        check_discrepancies(request, result["receipts"], name)
        outcomes[name] = score(result["receipts"], windows)

    require(campaign(receipts) == json.loads((TEST_DOCS / "surveillance46/resultats.json").read_text()),
            "les scores de disponibilité 46 ont changé")
    subprocess.run([sys.executable, "-B", TEST_DOCS / "surveillance45/controle.py", receipts],
                   stdout=sys.stderr, check=True)
    target = {name: case for name, case in outcomes.items()
              if cases[name][0] in TARGET_FAULTS and cases[name][1] == "registers"}
    return {"campagne": totals(list(outcomes.values())), "cibles_avec_index": totals(list(target.values())),
            "cibles_par_defaut": {fault: totals([case for name, case in target.items() if cases[name][0] == fault])
                                 for fault in TARGET_FAULTS},
            "essais": outcomes, "complements": complementary(reference, out / "complements", binary)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path, help="dossier essais du rejeu 45")
    parser.add_argument("out", type=Path, help="nouveau dossier de sortie")
    parser.add_argument("binary", type=Path, help="binaire gazflow-back de la révision à vérifier")
    args = parser.parse_args()
    try:
        result = evaluate(args.reference, args.out, args.binary)
        print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    except (OSError, ValueError, TypeError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Évaluation de la surveillance 47 interrompue. {error}")


if __name__ == "__main__":
    main()
