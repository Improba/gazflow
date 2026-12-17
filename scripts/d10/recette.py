"""Consolide les preuves R12 à R15 depuis les archives immuables, hors ligne."""

import argparse
from collections import Counter
import csv
from datetime import datetime, timedelta
import gzip
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
PROTOCOL = HERE / "protocole.json"
HOUR = timedelta(hours=1)
SHA = re.compile(r"[a-f0-9]{64}")
D07_TESTS = {
    "test_denial_and_disconnection_leave_no_output", "test_rejects_external_endpoint_or_invalid_audit",
    "test_uses_bearer_and_audited_response", "test_conversion_and_freshness_at_the_boundary",
    "test_d01_rejects_contradictory_values_and_absence_of_source_db", "test_identical_archive_and_d01_replay_with_outage",
    "test_original_d01_recipe_produces_the_same_arrival_journal", "test_rejects_bad_reference_and_wrong_unit",
    "test_rejects_cuts_at_end_and_outside_scada", "test_rejects_invalid_clock_and_empty_or_malformed_packets",
    "test_role_denial_and_collecting_is_separate_and_exclusive", "test_sqlite_refuses_journal_and_view_and_preserves_input",
    "test_equivalent_packets_leave_read_only_input_directory_unchanged", "test_scada_resume_refuses_a_modified_suffix",
    "test_sqlite_refuses_dangling_sidecar_and_wrong_schema", "test_sqlite_rejects_snapshot_changed_during_read",
}


class EvidenceMissing(ValueError):
    """Une pièce attendue reste indisponible."""


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def read_json(path):
    return json.loads(path.read_bytes())


class Catalog:
    def __init__(self, evidence, repository, archives):
        self.specs = evidence
        self.roots = {"repository": repository, "archives": archives}
        self.checked = {}

    def path(self, key):
        entry = self.specs[key]
        root = self.roots[entry["root"]]
        if root is None:
            raise EvidenceMissing(key)
        path = root / entry["path"]
        if key not in self.checked:
            try:
                checksum = digest(path)
            except FileNotFoundError as error:
                raise EvidenceMissing(key) from error
            require(checksum == entry["sha256"], f"empreinte différente ({key})")
            self.checked[key] = {"origin": entry["root"], "path": entry["path"], "sha256": checksum}
        return path

    def load(self, key):
        return read_json(self.path(key))


def historical(catalog, keys, check):
    missing = []
    for key in keys:
        try:
            catalog.path(key)
        except EvidenceMissing:
            missing.append(key)
    if missing:
        return {"status": "absent", "pieces_manquantes": missing}
    return {"status": "preuve_historique", "pieces": keys, **check(catalog)}


def d01_public(catalog):
    evidence = catalog.load("d01_public")
    replay = evidence["replay"]
    expected = {*(f"PS{i}" for i in range(1, 13) if i != 2), "MFS1", "MFS2", "MFS3"}
    require(evidence["kind"] == "open_simulation" and replay["physical_validation"] == "not_assessed",
            "nature H₂-SimNet incorrecte")
    require(replay["replay_match"] is True and set(replay["channels"]) == expected
            and len(replay["channels"]) == 14 and replay["values"] == 210000,
            "couverture D01 publique incorrecte")
    require(evidence["products"]["observations"]["values"] == replay["values"], "comptage D01 incohérent")
    return {"origine": "simulation_publique", "validation_physique": "non_evaluee", **replay}


def d01_synthetic(catalog):
    observations = catalog.load("d01_observations")
    arrivals = catalog.load("d01_arrivals")
    repeated = catalog.load("d01_repeat_arrivals")
    require(arrivals == repeated and len(arrivals) == len(observations["events"]) == 148,
            "rejeu synthétique D01 incomplet ou différent")
    dispositions = Counter(item["disposition"]["kind"] for item in arrivals)
    require(dispositions == {"applied": 146, "corrected": 1, "duplicate": 1}, "journal D01 incohérent")
    return {"origine": "simulation_synthetique", "arrivees": len(arrivals), "dispositions": dispositions,
            "rejeu_identique": True}


def statistical(catalog):
    verdicts = catalog.load("d02_statistics")
    require(set(verdicts) == {"PS2", "MFS4"}, "cible réservée D02 statistique omise")
    for channel, verdict in verdicts.items():
        full = verdict["all"]
        groups = verdict["by_status"]
        require(set(groups) == {"in_range", "extrapolation"} and full["samples"] == 15000
                and groups["in_range"]["samples"] == 12021 and groups["extrapolation"]["samples"] == 2979,
                f"couverture statistique D02 tronquée ({channel})")
        mae_ok = full["mae"] < full["persistence_mae"]
        coverage_ok = full["coverage"] >= 0.9
        require(verdict["mae_below_persistence"] is mae_ok and verdict["coverage_at_least_90_percent"] is coverage_ok
                and verdict["verdict"] == "fail" and not (mae_ok and coverage_ok),
                f"échec statistique réservé modifié ({channel})")
    return {"origine": "simulation_publique", "verdict": "echec", "canaux": verdicts}


def hydraulic(catalog):
    run = catalog.load("d02_run")
    score = catalog.load("d02_score")
    frames = run["frames"]
    require(len(frames) == 4200 and run["restart_verified"] is True and score["restart_verified"] is True,
            "couverture D02 hydraulique incomplète")
    states = {}
    for method in ("snapshot", "window"):
        times = [frame[method]["utc_ms"] for frame in frames]
        require(times == list(range(7200000, 7200000 + 4200 * 60000, 60000)), "grille D02 hydraulique tronquée")
        missing = [item["utc_ms"] for frame in frames if (item := frame[method])["outlet"] is None]
        values = score[method]
        require(len(missing) == values["outlet_unobservable"]
                and len(frames) - len(missing) == values["outlet_estimated"], "comptage des états D02 incohérent")
        states[method] = {**values, "sans_estimation_utc_ms": missing}
    require(score["paired_samples"] == 4191 and score["bias_flags_missed"] == 0, "comparaison D02 incomplète")
    return {"origine": "simulation_analytique", "methodes": states, "points_communs": score["paired_samples"],
            "mae_points_communs_pa": score["paired_mae_pa"], "reprise_identique": True}


def append_interval(collection, instant):
    if collection and collection[-1][1] == instant:
        collection[-1][1] = instant + HOUR
    else:
        collection.append([instant, instant + HOUR])


def d03(catalog):
    plan = catalog.load("d03_plan")
    source = catalog.load("d03_sources")
    scores = catalog.load("d03_scores")
    audit = catalog.load("d03_audit")
    require(scores["plan_sha256"] == catalog.checked["d03_plan"]["sha256"]
            and scores["sources_manifest_sha256"] == catalog.checked["d03_sources"]["sha256"]
            and scores["predictions_sha256"] == catalog.checked["d03_predictions"]["sha256"]
            and scores["input_sha256"] == {item["file"]: item["sha256"] for item in source["files"]},
            "chaîne d’empreintes D03 rompue")
    packed = {}
    require(set(scores["scenarios"]) == {"main", "sensitivity"}, "scénario de disponibilité D03 omis")
    for scenario, series in scores["scenarios"].items():
        require(set(series) == set(plan["series"]), "série publique D03 omise")
        for name, result in series.items():
            selected = result["selection_choice"]
            reserved = result["metrics"]["holdout"]
            counts = reserved["counts"]
            require(set(reserved["paired"]) == set(plan["methods"])
                    and (selected in plan["methods"] or (scenario == "sensitivity" and selected is None)),
                    "méthode de comparaison D03 omise")
            require(0 <= counts["paired"] <= counts["labeled"] <= counts["issued"] == 8760,
                    "dénominateur D03 incohérent")
            require(all(item["n"] == counts["paired"] for item in reserved["paired"].values()),
                    "dénominateur commun D03 incohérent")
            paired = reserved["paired"][selected] if selected is not None else None
            probe = selected or scores["scenarios"]["main"][name]["selection_choice"]
            packed[scenario, name] = {"methode": selected, "comptages": counts, "points_communs": paired,
                                      "couverture_90_atteinte": paired["coverage"] >= 0.9 if paired else None,
                                      "par_methode": reserved["by_method"], "methode_des_absences": probe,
                                      "sans_prevision": [], "sans_observation_publique": []}
    last, seen, labeled = {}, Counter(), Counter()
    with gzip.open(catalog.path("d03_predictions"), "rt", encoding="utf-8", newline="") as handle:
        for row in csv.DictReader(handle):
            if row["window"] != "holdout":
                continue
            key = row["scenario"], row["series"]
            entry = packed[key]
            if row["method"] != entry["methode_des_absences"]:
                continue
            utc = datetime.fromisoformat(row["issued_at_utc"])
            require(key not in last or utc == last[key] + HOUR, "créneau réservé D03 omis ou dupliqué")
            last[key] = utc
            seen[key] += 1
            if not row["prediction_mwh"]:
                append_interval(entry["sans_prevision"], utc)
            if not row["actual_mwh"]:
                append_interval(entry["sans_observation_publique"], utc)
            else:
                labeled[key] += 1
    results = {}
    for (scenario, name), entry in packed.items():
        require(seen[scenario, name] == entry["comptages"]["issued"]
                and labeled[scenario, name] == entry["comptages"]["labeled"], "couverture réelle D03 différente du score")
        for key in ("sans_prevision", "sans_observation_publique"):
            entry[key] = [[start.isoformat(), end.isoformat()] for start, end in entry[key]]
        results.setdefault(scenario, {})[name] = entry
    return {"origine": "mesures_publiques_agregees", "unite": plan["units"], "disponibilite": plan["availability"],
            "audit_causal": audit, "scenarios": results}


def d04(catalog):
    score = catalog.load("d04_score")
    protocol = catalog.load("d04_protocol")
    limits = protocol["acceptance"]
    require(score["protocol_sha256"] == catalog.checked["d04_protocol"]["sha256"], "protocole D04 différent")
    cycle = protocol["cycle"]
    grid = set(range(cycle["start_utc_ms"], cycle["end_utc_ms"] + 1, cycle["cadence_ms"]))
    expired, unavailable = score["catch_up_expired_utc_ms"], score["input_unavailable_utc_ms"]
    require(len(expired) == limits["expired_catch_up_cycles"] and len(unavailable) == limits["expired_or_missing_input_cycles"]
            and len(set(expired + unavailable)) == len(expired + unavailable) and set(expired + unavailable) <= grid,
            "intervalles non calculés D04 omis ou dupliqués")
    require(len(grid) == limits["cycles"] and sum(score["statuses"].values()) == 4 * len(grid)
            and score["statuses"]["complete"] - 4 * len(expired) == limits["valid_calculated_windows"],
            "couverture des fenêtres D04 incorrecte")
    return {"origine": "simulation_analytique", "cycles_attendus": len(grid), "continu": score["statuses"],
            "fenetres_completes_apres_reprise": limits["valid_calculated_windows"],
            "rattrapage_perime_utc_ms": expired, "etat_indisponible_utc_ms": unavailable,
            "erreur_max_pression_pa": score["pressure_max_abs_error_pa"],
            "residu_masse_max_kg": score["mass_balance_max_abs_kg"], "reprise_verifiee": score["restart_verified"],
            "echec_budget_visible": score["budget_failure_verified"]}


def d05(catalog):
    score = catalog.load("d05_score")
    protocol = catalog.load("d05_protocol")
    public = catalog.load("d05_public")
    expected = {run["id"]: run["samples"] for run in protocol["scenarios"]["holdout"]}
    actual = {run["id"]: run["frames"] for run in score["runs"]}
    require(actual == expected and len(score["runs"]) == len(expected), "trajectoire ou créneau D05 omis")
    require(score["input_sha256"]["protocol"] == catalog.checked["d05_protocol"]["sha256"]
            and public["proof_sha256"]["holdout-score.json"] == catalog.checked["d05_score"]["sha256"],
            "chaîne d’empreintes D05 rompue")
    for kind in ("simulated_loss", "instrument_drift", "unavailable"):
        data = score["total"][kind]
        require(data["frames"] == sum(expected.values()) and data["runs"] == len(expected)
                and data["missed_events"] == sum(len(run["kinds"][kind]["missed"]) for run in score["runs"]),
                "couverture ou événement manqué D05 omis")
    return {"origine": "simulation_synthetique", "total": score["total"], "par_regime": score["by_regime"],
            "criteres": score["gates"], "periodes_non_observables": {run["id"]: run["unobservable"] for run in score["runs"]}}


def d07_transport(catalog):
    proof = catalog.load("d07_transport")
    transports = proof["transport_sha256"]
    require(set(transports) == {"base", "fichier", "flux"} and transports["base"] == transports["fichier"] == transports["flux"],
            "transport R15 omis ou différent")
    require(proof["d07_unique_ids"] == 100 and proof["d07_arrivals"] == 105 and proof["d07_dispositions"]["duplicate"] == 5
            and all(entry["after_packets"] == 40 for entry in proof["transport_events"])
            and [entry["kind"] for entry in proof["transport_events"]] == ["disconnected", "resumed"],
            "couverture R15 ou coupure incorrecte")
    require(proof["freshness"]["Q_AVAL"]["age_ms"] == 61000 and proof["freshness"]["Q_AVAL"]["state"] == "stale",
            "périmé D07 omis")
    return {"origine": "simulation_synthetique", "droits_reels": "non_evalues_dans_cette_preuve", **proof}


def d07_protected(raw):
    text = raw.decode("utf-8")
    if re.search(r"^FAILED\b", text, re.MULTILINE):
        return {"status": "echec", "raison": "la recette D07 a échoué"}
    passed = re.findall(r"^(test_[a-z0-9_]+) \(.*\) \.\.\. ok$", text, re.MULTILINE)
    protected = (
        set(passed) == D07_TESTS and len(passed) == len(D07_TESTS)
        and re.search(rf"^Ran {len(D07_TESTS)} tests in ", text, re.MULTILINE) and re.search(r"^OK$", text, re.MULTILINE)
        and "Refus vérifié (service d’autorisation D06 inaccessible)" in text
        and "Refus vérifié (autorisation D06 indisponible)" in text
    )
    attested = bool(protected and re.search(r"^Attestation D07 v3 vérifiée et réécriture coordonnée refusée$",
                                           text, re.MULTILINE))
    return {"status": "verifie" if attested else "incomplet", "origine": "simulation_synthetique",
            "test_droits_reels": bool(protected), "attestation_v3_verifiee": attested, "tests_observes": len(passed),
            "tests_manquants": sorted(D07_TESTS - set(passed))}


def distinct_keys(pairs):
    value = dict(pairs)
    require(len(value) == len(pairs), "clé JSON répétée dans la preuve")
    return value


def browser_log(raw, label, valid):
    text = raw.decode("utf-8")
    if re.search(r"^(?:FAILED\b|(?:[A-Za-z]*Error)\b|Traceback\b)", text, re.MULTILINE):
        return {"status": "echec", "raison": f"échec navigateur {label}"}
    # Each runner emits exactly one terminal JSON object, optionally after sha256sum.
    first = re.search(r"^[ \t]*\{", text, re.MULTILINE)
    if not first:
        return {"status": "incomplet", "raison": f"résumé {label} absent ou multiple"}
    start = first.start()
    markers = [line for line in text[:start].splitlines() if "/gazflow-back" in line]
    server = None
    if markers:
        match = re.fullmatch(r"([0-9a-f]{64})  /build/(?:debug|release)/gazflow-back", markers[0])
        if len(markers) != 1 or not match:
            return {"status": "incomplet", "raison": f"empreinte serveur {label} ambiguë ou invalide"}
        server = match[1]
    try:
        value = json.loads(text[start:], object_pairs_hook=distinct_keys)
        require(valid(value), "résumé incohérent")
    except (ValueError, KeyError, TypeError):
        return {"status": "incomplet", "raison": f"résumé {label} incomplet ou contradictoire"}
    return {"status": "verifie", "origine": "simulation_synthetique", "preuve": value, "server_sha256": server}


def d06_browser(raw):
    def valid(value):
        flags = {"approvalReadBack", "preparationRoleControls", "loginAfterReturning"}
        roles = value["authenticatedRoles"]
        steps, blocks = value["acceptedSteps"], value["campaignBlocks"]
        return (set(value) == flags | {"authenticatedRoles", "acceptedSteps", "campaignBlocks"}
                and all(value[key] is True for key in flags)
                and isinstance(roles, list) and sorted(roles) == ["editor", "reader", "validator"]
                and type(steps) is int and type(blocks) is int and 0 < blocks <= steps <= 16 * blocks)

    return browser_log(raw, "D06", valid)


def check_proposal(archive, replay):
    uuid = r"[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}"
    hashes = {"zip_sha256", "demande_sha256", "calendrier_sha256", "projections_sha256", "bilan_sha256"}
    require(set(replay) == hashes | {"variante_id", "calcul_id", "exécutions", "approbations"}
            and all(SHA.fullmatch(replay[key]) for key in hashes)
            and re.fullmatch(uuid, replay["variante_id"]) and re.fullmatch("c10-" + uuid, replay["calcul_id"]),
            "identité ou empreinte du rejeu D08 absente")
    runs = [archive, *replay["exécutions"]]
    require(isinstance(replay["exécutions"], list) and len(runs) == len(set(runs)) == 3
            and all(re.fullmatch(r"transient-[a-f0-9]{32}", key) for key in runs),
            "deux nouvelles exécutions D08 attendues")
    reviews = replay["approbations"]
    if reviews is None:
        return "non_observable"
    require(isinstance(reviews, list) and len(reviews) == 3
            and all(set(review) == {"run_id", "revision_sha256", "approval"}
                    and review["run_id"] == key and SHA.fullmatch(review["revision_sha256"])
                    and review["approval"] is None for key, review in zip(runs, reviews))
            and len({review["revision_sha256"] for review in reviews}) == 3,
            "décisions ou révisions D08 incompatibles")
    return "aucune_approbation_observee"


def d08_browser(raw, require_replay=False):
    def valid(value):
        plans = {"plan_antérieur", "plan_proposé"}
        flags = {"rejet_état_périmé", "rejet_renomination_future"}
        required = plans | flags | {"archive", "réseau_sha256"}
        return (set(value) in (required, required | {"rejeu_proposition"})
                and all(value[key] is True for key in flags)
                and SHA.fullmatch(value["réseau_sha256"])
                and all(re.fullmatch(r"D08 · [a-f0-9]{64}", value[key]) for key in plans)
                and value["plan_antérieur"] != value["plan_proposé"]
                and isinstance(value["archive"], str) and bool(value["archive"].strip()))

    result = browser_log(raw, "D08", valid)
    if result["status"] != "verifie":
        return result
    summary = result["preuve"]
    state = "absent"
    if "rejeu_proposition" in summary:
        try:
            state = check_proposal(summary["archive"], summary["rejeu_proposition"])
        except (ValueError, KeyError, TypeError):
            return {"status": "incomplet", "raison": "rejeu de proposition D08 incohérent"}
    result["decisions_rejeu"] = state
    if require_replay and state != "aucune_approbation_observee":
        result.update(status="incomplet", raison="rejeu D08 protégé absent ou décisions inobservables")
    return result


def check_d09_recovery(report, criteria):
    gap = report["gap_at_restart"]
    slot = report["slots"][gap["id"]]
    require(report["loss_after_capture"]["jobs"] == criteria["missing_job_ids"]
            and SHA.fullmatch(gap["accepted_input_sha256"])
            and slot["input_sha256"] == gap["accepted_input_sha256"]
            and isinstance(gap["start_utc"], str) and gap["start_utc"]
            and gap["start_utc"] == slot["start_utc"], "créneau D09 resoumis différent de celui perdu après capture")

    def restored(revisions):
        return (isinstance(revisions, list) and len(revisions) == 3
                and all(SHA.fullmatch(value) for value in revisions)
                and revisions[0] == revisions[2] != revisions[1])

    network = report["network"]
    require(network["stale_submission"] == 409
            and restored([network["before"], network["during"], network["after"]]),
            "révision réseau D09 non rétablie ou soumission périmée acceptée")
    connector = report["connector"]
    require(restored(connector["mapping_sha256"]) and connector["pressure"] == ["fresh", "stale", "fresh"],
            "correspondance ou décision de fraîcheur D07 non rétablie dans D09")


def protected_restore(report, criteria):
    manifest = report["manifest"]
    evidence = manifest["evidence"]
    inventory = report["inventory"]
    snapshot, losses = inventory["snapshot"], report["loss_after_capture"]
    require(not report.get("failure") and manifest["format"] == "gazflow-sqlite-snapshot/v1" and SHA.fullmatch(manifest["sha256"])
            and evidence["protected"] is True and evidence["connector_attestations"] > 0
            and type(evidence["approvals"]) is int and evidence["approvals"] >= 0
            and all(0 <= report[key] < float("inf") for key in ("backup_s", "restore_s")),
            "sauvegarde protégée D09 absente")
    require(SHA.fullmatch(report["snapshot_inventory_sha256"])
            and snapshot == inventory["restored_offline"]
            and snapshot["jobs"] == evidence["jobs"] == criteria["queued_jobs"] + 2
            and snapshot["audit"] == evidence["audit_events"] > 0 and losses["audit"]
            and all(isinstance(losses[table], list)
                    and inventory["live_at_crash"][table] == snapshot[table] + len(losses[table])
                    for table in ("jobs", "blocks", "audit")),
            "inventaires de restauration D09 contradictoires")
    day = report["resumed"]
    require(all(SHA.fullmatch(day[key]) for key in ("input_sha256", "blocks_sha256", "result_sha256"))
            and snapshot["blocks"] == day["blocks"] + report["coverage_at_restart"]["blocks"],
            "blocs de restauration D09 incohérents")
    return {"sauvegarde_sha256": manifest["sha256"], "inventaire_sha256": report["snapshot_inventory_sha256"],
            "retour_s": report["restore_s"], "approbations_dans_capture": evidence["approvals"]}


def d09_current(raw, catalog, strict=False):
    report = json.loads(raw, object_pairs_hook=distinct_keys)
    require(report["schema"] in ("gazflow-continuity/v1", "gazflow-continuity/v2"), "version du rapport D09 invalide")
    criteria = catalog.load("d09_criteria")
    require(report["criteria_sha256"] == catalog.checked["d09_criteria"]["sha256"] and report["criteria"] == criteria,
            "critères D09 différents")
    if report["passed"] is not True:
        return {"status": "echec", "etape": report["stage"], "raison": report.get("failure"),
                "reprise": report.get("coverage_at_restart"), "creneau_absent": report.get("gap_at_restart")}
    require("coverage_at_restart" in report and "gap_at_restart" in report, "période D09 non calculée omise")
    prefix, gap, connector = report["coverage_at_restart"], report["gap_at_restart"], report["connector"]
    require(report["stage"] == "complete" and prefix["complete"] is False
            and prefix["requested_end_s"] == criteria["day_s"] and prefix["last_durable_time_s"] < criteria["day_s"]
            and prefix["blocks"] >= criteria["min_running_blocks"] and gap["id"] in criteria["missing_job_ids"]
            and gap["lookup_http"] == 404 and gap["duration_s"] > 0, "période D09 non calculée omise")
    require(report["reference"] == report["resumed"] and report["resumed"]["outputs"] == criteria["expected_hourly_outputs"]
            and report["resumed"]["horizon_s"] == criteria["day_s"] and report["attempts"] == criteria["expected_day_attempts"]
            and report["restored_inventory_sha256"] == report["snapshot_inventory_sha256"], "reprise D09 incomplète")
    slots = report["slots"]
    require(len(slots) == criteria["queued_jobs"] + len(criteria["missing_job_ids"])
            and {key for key, slot in slots.items() if slot["reissued"] is True} == set(criteria["missing_job_ids"]),
            "créneau resoumis D09 omis")
    require(connector["next_sequence"] == criteria["transport_checkpoint"] + 1 and connector["packets"] == criteria["packets"]
            and connector["unique"] == criteria["unique_events"] and connector["invalid_unit_rejected"] is True
            and report["protection"] == {"no_registry_rejected": True, "anonymous": 401, "reader_write": 403},
            "reprise des connecteurs ou droits D09 incomplets")
    timings = {"read": (report["read_recovery_s"], criteria["max_recovery_to_authorized_read_s"]),
               "day": (report["day_recovery_s"], criteria["max_recovery_to_complete_day_s"]),
               "ingest": (connector["restart_s"], criteria["max_replay_connector_s"]),
               "admission": (report["max_submit_s"], criteria["max_single_submit_s"])}
    require(report["budgets_met"] == {key: True for key in timings}
            and all(0 <= actual <= limit for actual, limit in timings.values()), "budget de reprise D09 dépassé")
    attested = report["schema"] == "gazflow-continuity/v2" and connector.get("attestation_restored") is True
    if attested:
        check_d09_recovery(report, criteria)
    evidence = report["manifest"]["evidence"] if "manifest" in report else {}
    if "approved_decision" in report or ("approvals" in evidence and evidence["approvals"] != 0):
        # Les anciennes captures sans décision restent lisibles.
        from d09.decision import check_decision
        check_decision(report)
    if "server_sha256" in report:
        require(SHA.fullmatch(report["server_sha256"]), "empreinte serveur D09 invalide")
    return {"status": "verifie" if attested else "incomplet", "attestation_restauree": attested,
            "server_sha256": report.get("server_sha256"),
            "restauration_protegee": protected_restore(report, criteria) if strict and attested else None,
            "origine": "simulation_synthetique", "reprise": prefix, "creneau_absent": gap,
            "inventaire": report["inventory"], "pertes_apres_capture": report["loss_after_capture"],
            "horizon_final": report["resumed"], "connecteur": connector, "delais_et_limites_s": timings}


def recent(path, check):
    if not path:
        return {"status": "absent"}
    try:
        raw = path.read_bytes()
    except FileNotFoundError:
        return {"status": "absent", "path": str(path)}
    try:
        result = check(raw)
    except (KeyError, ValueError, TypeError) as error:
        result = {"status": "incomplet", "raison": str(error)}
    return {"path": str(path), "sha256": sha256(raw).hexdigest(), **result}


def current_evidence(catalog, d07_log, d08_log, d09_report, d06_log=None, require_same_server=False, require_replay=False):
    required = require_same_server or d06_log is not None
    current = {"D06_navigateur": recent(d06_log, d06_browser),
               "D07_protection": recent(d07_log, d07_protected),
               "D08_navigateur": recent(d08_log, lambda raw: d08_browser(raw, require_replay)),
               "D09": recent(d09_report, lambda raw: d09_current(raw, catalog, required or require_replay))}
    # D07's protected test transcript does not identify an executable.
    digests = {key: current[key].get("server_sha256") for key in ("D06_navigateur", "D08_navigateur", "D09")}
    missing = [key for key, value in digests.items() if not value]
    mixed = len(set(digests.values()) - {None}) > 1
    status = "echec" if mixed else "incomplet" if missing else "verifie"
    complete = all(case["status"] == "verifie" for key, case in current.items()
                   if required or key != "D06_navigateur")
    return {"verifications_courantes": current,
            "rapprochement_serveur": {"status": status, "exige": required, "empreintes": digests,
                                       "empreintes_manquantes": missing},
            "verifications_courantes_completes": complete and not mixed and (not required or not missing)}


def consolidate(catalog, d07_log, d08_log, d09_report, d06_log=None, require_same_server=False, require_replay=False):
    measured = {"D03": historical(catalog, ("d03_plan", "d03_sources", "d03_scores", "d03_audit", "d03_predictions"), d03)}
    simulated = {
        "D01_H2_SimNet": historical(catalog, ("d01_public",), d01_public),
        "D01_synthetique": historical(catalog, ("d01_observations", "d01_arrivals", "d01_repeat_arrivals"), d01_synthetic),
        "D02_statistique": historical(catalog, ("d02_statistics",), statistical),
        "D02_hydraulique": historical(catalog, ("d02_run", "d02_score"), hydraulic),
        "D04": historical(catalog, ("d04_score", "d04_protocol"), d04),
        "D05": historical(catalog, ("d05_score", "d05_protocol", "d05_public"), d05),
        "D07_transport": historical(catalog, ("d07_transport",), d07_transport),
    }
    current = current_evidence(catalog, d07_log, d08_log, d09_report, d06_log, require_same_server, require_replay)
    return {"observations_mesurees": measured, "simulations": simulated, **current,
            "preuves_verifiees": catalog.checked, "mesures_hydrauliques_locales": {"status": "absent"},
            "validation_terrain": "non_evaluee", "trace_complete": all(case["status"] != "absent" for case in
                (*measured.values(), *simulated.values()))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archives", type=Path, help="racine des preuves historiques en lecture seule")
    parser.add_argument("--d06-log", type=Path, help="sortie complète de test-d06-browser.cjs avec empreinte serveur")
    parser.add_argument("--require-same-server", action="store_true",
                        help="exiger les preuves courantes et le même binaire D06, D08 et D09")
    parser.add_argument("--require-proposal-replay", action="store_true",
                        help="exiger les preuves courantes et deux rejeux de la proposition D08 en mode protégé")
    parser.add_argument("--d07-log", type=Path, help="sortie complète de recette_d07.py")
    parser.add_argument("--d08-log", type=Path, help="sortie complète de test-d08-browser.cjs")
    parser.add_argument("--d09-report", type=Path, help="rapport JSON produit par continuite.py")
    parser.add_argument("--require-current", action="store_true", help="exiger les vérifications courantes et les pièces historiques")
    args = parser.parse_args()
    try:
        protocol = read_json(PROTOCOL)
        require(protocol["schema_version"] == "gazflow-replay-d10-protocol/v1", "version du protocole D10 invalide")
        catalog = Catalog(protocol["evidence"], HERE.parents[1], args.archives)
        report = consolidate(catalog, args.d07_log, args.d08_log, args.d09_report,
                             args.d06_log, args.require_same_server, args.require_proposal_replay)
        print(json.dumps({"schema_version": "gazflow-replay-d10/v1", "protocole_sha256": digest(PROTOCOL), **report},
                         ensure_ascii=False, indent=2, sort_keys=True, allow_nan=False))
        if (args.require_current or args.require_same_server or args.require_proposal_replay) and not (
                report["trace_complete"] and report["verifications_courantes_completes"]):
            return 1
    except (OSError, KeyError, ValueError, TypeError) as error:
        print(f"Recette D10 : {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
