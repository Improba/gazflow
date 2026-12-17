#!/usr/bin/env python3
"""Relecture de la décision de perte R14 sur les seuls fichiers réservés scellés."""

import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
LOSS = "simulated_loss"
SECTION_IDS = ("amont", "aval", "milieu")
ARITHMETIC_TOLERANCE = 2e-10


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def read(path, digest=None):
    raw = path.read_bytes()
    if digest is not None:
        require(sha256(raw).hexdigest() == digest, f"Empreinte incorrecte : {path.name}")
    return json.loads(raw)


def balance(now, earlier, duration):
    """Calcul algébrique sur les seuls débits et inventaires présents."""
    if now is None or earlier is None:
        return None
    change = now["linepack_kg"]["value"] - earlier["linepack_kg"]["value"]
    residual = now["inflow_kg_s"]["value"] - now["outflow_kg_s"]["value"] - change / duration
    bound = now["inflow_kg_s"]["bound"] + now["outflow_kg_s"]["bound"]
    bound += (now["linepack_kg"]["bound"] + earlier["linepack_kg"]["bound"]) / duration
    return {"r": residual, "b": bound, "L": residual - bound, "U": residual + bound}


def loss_decision(balances, streak, guard, confirmations):
    candidates = []
    for section, evidence in balances.items():
        streak[section] = streak[section] + 1 if evidence and evidence["L"] > guard else 0
        if evidence is None or evidence["U"] > guard:
            candidates.append(section)
    if max(streak.values()) < confirmations:
        return None
    return {"candidates": candidates, "resolved": candidates[0] if len(candidates) == 1 else None}


def trace(case, raw, saved, thresholds):
    cadence = thresholds["cadence_ms"]
    time_grid = [item * cadence for item in range(case["samples"])]
    require([item["utc_ms"] for item in raw] == time_grid == [item["utc_ms"] for item in saved],
            f"Grille réservée divergente : {case['id']}")
    previous = None
    streak = dict.fromkeys(SECTION_IDS, 0)
    frames, differences = [], []
    for frame, assessment in zip(raw, saved):
        require(tuple(sorted(frame["sections"])) == SECTION_IDS, "Liste des sections différente")
        raw_balances = {
            section: balance(frame["sections"][section],
                             previous["sections"][section] if previous else None, cadence / 1000)
            for section in SECTION_IDS
        }
        cycles = previous and previous["cycle"] is not None and frame["cycle"] is not None
        balances = raw_balances if cycles else dict.fromkeys(SECTION_IDS)
        expected_names = {section for section in SECTION_IDS if balances[section] is not None}
        require(set(assessment["balances"]) == expected_names
                and set(assessment["unobservable_sections"]) == set(SECTION_IDS) - expected_names,
                f"Observabilité différente : {case['id']} à {frame['utc_ms']}")
        for section in expected_names:
            saved_balance = assessment["balances"][section]
            for field, key in (("residual_kg_s", "r"), ("half_width_kg_s", "b")):
                require(math.isclose(saved_balance[field], balances[section][key], rel_tol=0,
                                     abs_tol=ARITHMETIC_TOLERANCE),
                        f"Bilan différent : {case['id']}, {section} à {frame['utc_ms']}")
        expected = loss_decision(balances, streak, thresholds["balance_guard_kg_s"],
                                 thresholds["confirmation_samples"])
        alarms = [item["location"] for item in assessment["alarms"] if item["kind"] == LOSS]
        if alarms != ([expected] if expected is not None else []):
            differences.append({"utc_ms": frame["utc_ms"], "archive": alarms, "règle": expected})
        frames.append({
            "utc_ms": frame["utc_ms"], "cycles_admis": bool(cycles), "cycle_présent": frame["cycle"] is not None,
            "balances": balances, "bilans_algébriques": raw_balances, "séries_confirmées": streak.copy(),
            "perte": alarms[0] if alarms else None,
            "indisponibilité": any(item["kind"] == "unavailable" for item in assessment["alarms"]),
            "entrées_manquantes": assessment["missing_inputs"],
        })
        previous = frame
    return frames, differences


def span(values):
    return [min(values), max(values)] if values else None


def selected(event, frames, thresholds):
    start, end = event["start_utc_ms"], event["end_utc_ms"]
    section = event["place"]
    window = [frame for frame in frames if start <= frame["utc_ms"] <= end]
    points = [frame["balances"][section] for frame in window if frame["balances"][section] is not None]
    onsets = [frame for index, frame in enumerate(frames) if frame["perte"] is not None
              and (index == 0 or frames[index - 1]["perte"] is None)]
    first = next((frame for frame in onsets if start <= frame["utc_ms"] <= end), None)
    guard = thresholds["balance_guard_kg_s"]
    max_streak = max(frame["séries_confirmées"][section] for frame in window)
    raw = [frame["bilans_algébriques"][section] for frame in window
           if frame["balances"][section] is None and frame["bilans_algébriques"][section] is not None]
    first_unique = None
    if first is not None:
        location = first["perte"]
        if section not in location["candidates"]:
            category = "section annotée exclue"
        elif location["resolved"] == section:
            category = "détectée, localisation unique"
        else:
            category = "détectée, localisation ambiguë"
        first_unique = next((frame["utc_ms"] for frame in window
                             if frame["utc_ms"] >= first["utc_ms"] and frame["perte"]
                             and frame["perte"]["resolved"] == section), None)
    elif not points:
        category = "non-observabilité du bilan"
    elif all(point["L"] <= guard for point in points):
        category = "seuil non franchi"
    elif max_streak < thresholds["confirmation_samples"]:
        category = "confirmation insuffisante"
    else:
        category = "absence de première émission appariée"
    ambiguity = []
    if first is not None:
        for name in first["perte"]["candidates"]:
            if name == section:
                continue
            resumed = next((frame for frame in window if frame["utc_ms"] >= first["utc_ms"]
                            and frame["balances"][name] is not None), None)
            ambiguity.append({"section": name, "bilan_à_l’émission": first["balances"][name],
                              "premier_bilan_admis": resumed["utc_ms"] if resumed else None,
                              "premier_bilan": resumed["balances"][name] if resumed else None})
    return {
        "fenêtre_utc_ms": [start, end], "section": section, "catégorie": category,
        "créneaux_annotés": len(window), "créneaux_observables": len(points),
        "créneaux_sans_cycle": sum(not frame["cycle_présent"] for frame in window),
        "créneaux_avec_alarme_indisponibilité": sum(frame["indisponibilité"] for frame in window),
        "plages_kg_s": {name: span([point[name] for point in points]) for name in ("r", "L", "U")},
        "franchissements_borne_inférieure": sum(point["L"] > guard for point in points),
        "plus_longue_confirmation": max_streak,
        "bilans_algébriques_hors_admission": {"créneaux": len(raw), "L_kg_s": span([p["L"] for p in raw])},
        "première_émission": first["utc_ms"] if first else None,
        "candidats": first["perte"]["candidates"] if first else None,
        "bilans_à_l’émission": first["balances"] if first else None,
        "ambiguïté": ambiguity, "première_localisation_unique": first_unique,
        "premier_cycle_après_fenêtre": next((frame["utc_ms"] for frame in frames
                                             if frame["utc_ms"] > end and frame["cycle_présent"]), None),
        "premier_bilan_après_fenêtre": next((frame["utc_ms"] for frame in frames
                                             if frame["utc_ms"] > end and frame["balances"][section]), None),
    }


def indexed(payload, version):
    require(payload["schema_version"] == version, f"Version inattendue : {version}")
    runs = {run["id"]: run for run in payload["runs"]}
    require(len(runs) == len(payload["runs"]), "Identifiants réservés répétés")
    return runs


def inspect(archive, inputs):
    docs = ROOT / "docs/testing"
    manifest_path = docs / "incidents-d05-empreintes.json"
    manifest = read(manifest_path)
    require(manifest_path.read_bytes() == (inputs / "manifest.json").read_bytes(),
            "Manifeste historique différent de la référence")
    protocol = read(docs / "incidents-d05-protocole.json", manifest["protocol_sha256"])
    hashes = manifest["files"]
    observations = indexed(read(inputs / "holdout-observations.json", hashes["holdout-observations.json"]),
                           "gazflow-incidents-observations/v1")
    truth = indexed(read(inputs / "holdout-truth.json", hashes["holdout-truth.json"]),
                    "gazflow-incidents-truth/v1")
    thresholds = read(inputs / "thresholds.json", hashes["thresholds.json"])
    require(thresholds == protocol["thresholds"], "Seuils historiques différents du protocole")
    summary = read(docs / "incidents-d05-resultats.json")
    proofs = summary["proof_sha256"]
    diagnoses = read(archive / "holdout-diagnoses.json", proofs["holdout-diagnoses.json"])
    repeated = read(archive / "holdout-repeat.json", proofs["holdout-repeat.json"])
    require(repeated == diagnoses and proofs["holdout-repeat.json"] == proofs["holdout-diagnoses.json"],
            "Deuxième diagnostic réservé différent")
    score = read(archive / "holdout-score.json", proofs["holdout-score.json"])["total"][LOSS]
    require(diagnoses["observations_sha256"] == hashes["holdout-observations.json"]
            and diagnoses["thresholds_sha256"] == hashes["thresholds.json"],
            "Diagnostic lié à d’autres données")
    saved = indexed(diagnoses, "gazflow-incidents-diagnoses/v1")
    cases = protocol["scenarios"]["holdout"]
    require({case["id"] for case in cases} == observations.keys() == truth.keys() == saved.keys(),
            "Partition réservée incomplète")
    events, errors = [], []
    slots, false_slots, false_events, negative_slots = 0, 0, 0, 0
    for case in cases:
        run = case["id"]
        frames, differences = trace(case, observations[run]["frames"], saved[run]["assessments"], thresholds)
        errors.extend({"rejeu": run, **entry} for entry in differences)
        slots += len(frames)
        losses = [item for item in truth[run]["events"] if item["kind"] == LOSS]
        require(case["regime"] == truth[run]["regime"] and len(losses) <= 1,
                f"Régime ou nombre de pertes par trajectoire incompatible : {run}")
        if losses:
            event = losses[0]
            setting, = (item for item in case["events"] if item["kind"] == LOSS)
            require((event["place"], event["start_utc_ms"], event["end_utc_ms"])
                    == (setting["place"], setting["from"] * thresholds["cadence_ms"],
                        setting["through"] * thresholds["cadence_ms"]),
                    f"Vérité et protocole incompatibles : {run}")
            detail = selected(event, frames, thresholds)
            events.append({"rejeu": run, "régime": case["regime"], "perte_prescrite_kg_s": setting["magnitude"],
                           **detail})
        else:
            event = None
        used = False
        active = False
        for frame in frames:
            inside = event and event["start_utc_ms"] <= frame["utc_ms"] <= event["end_utc_ms"]
            has_alarm = frame["perte"] is not None
            negative_slots += int(not inside)
            false_slots += int(has_alarm and not inside)
            if has_alarm and not active:
                if inside and not used:
                    used = True
                else:
                    false_events += 1
            active = has_alarm
    detected = [item for item in events if item["première_émission"] is not None]
    count = {
        "runs": len(cases), "frames": slots, "true_events": len(events),
        "detected_events": len(detected), "missed_events": len(events) - len(detected),
        "missed_fully_unobservable": sum(not item["créneaux_observables"] for item in events
                                         if item["première_émission"] is None),
        "negative_frames": negative_slots, "false_alarm_frames": false_slots, "false_alarm_events": false_events,
    }
    require(all(score[key] == value for key, value in count.items()), "Comptes réservés différents du score scellé")
    uniquely_correct = sum(item["catégorie"] == "détectée, localisation unique" for item in detected)
    coverage = sum(item["section"] in item["candidats"] for item in detected)
    require(score["locations"]["correct_unique"] == uniquely_correct
            and score["locations"]["candidate_coverage"] == coverage / len(detected)
            and score["locations"]["ambiguous"] == sum(len(item["candidats"]) > 1 for item in detected),
            "Localisations différentes du score scellé")
    return {"seuils_figés": thresholds, "comptes": count, "désaccords_règle_archive": errors,
            "localisation_à_l’émission": {"uniques_justes": uniquely_correct, "section_incluse": coverage},
            "pertes": events}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="Preuves D05 avec le sous-dossier entrees")
    args = parser.parse_args(argv)
    try:
        result = inspect(args.archive, args.archive / "entrees")
    except (OSError, ValueError, KeyError, TypeError) as exc:
        print(f"Preuves incohérentes : {exc}", file=sys.stderr)
        return 2
    print(json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False))
    return int(bool(result["désaccords_règle_archive"]))


if __name__ == "__main__":
    sys.exit(main())
