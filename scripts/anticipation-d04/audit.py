#!/usr/bin/env python3
"""Exercise and audit D04 from public synthetic inputs with a separate truth file."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess

MINUTE_MS = 60_000
DAY_MS = 24 * 60 * MINUTE_MS


def load(path):
    return json.loads(path.read_bytes())


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def check(condition, message):
    if not condition:
        raise ValueError(message)


def write(path, value):
    with path.open("x", encoding="utf-8") as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)
        stream.write("\n")


def reports(directory):
    data = [load(path) for path in sorted((directory / "cycles").glob("*.json"))]
    result = {report["issued_utc_ms"]: report for report in data}
    check(len(result) == len(data), "créneau dupliqué")
    return result


def call(binary, obs, journal, *args, success=True):
    result = subprocess.run([binary, obs, journal, *map(str, args)], capture_output=True, check=False)
    if not success:
        check(result.returncode != 0, "une reprise incompatible a été acceptée")
        return result.stderr.decode().strip()
    check(result.returncode == 0, f"échec du rejeu dans {journal} : {result.stderr.decode().strip()}")
    return json.loads(result.stdout)


def scored_windows(reports_by_time, observations, truth, case, acceptance):
    source = {event["id"]: event for event in observations["events"]}
    status = Counter()
    pressure_error = max_mass_error = demand_error = max_limit_lag_ms = 0
    earlier_stress_limits = nominal_limits = 0
    start, end = case["start_utc_ms"], case["end_utc_ms"]
    check(list(reports_by_time) == list(range(start, end + 1, case["cadence_ms"])), "grille incomplète")
    for issued, report in reports_by_time.items():
        check(report["schema_version"] == "gazflow-anticipation/v1", "version inattendue")
        check(not report["budget_exceeded"], f"budget dépassé à {issued}")
        check(report["checkpoint"]["utc_ms"] == issued, "checkpoint incohérent")
        variants_by_horizon = {}
        for knot in report["forecast"]:
            target = truth[knot["utc_ms"]]
            check(knot["latest_received_utc_ms"] <= issued, "entrée reçue après émission")
            for field in ("pressure_event_id", "withdrawal_event_id"):
                event = source[knot[field]]
                check(event["measured_utc_ms"] == knot["utc_ms"] - DAY_MS, "historique mal aligné")
                check(event["received_utc_ms"] <= issued, "entrée future utilisée")
            demand_error = max(demand_error, abs(knot["withdrawal_kg_s"] - target["flow_kg_s"]))
        for window in report["windows"]:
            status[window["status"]] += 1
            check(window["start_utc_ms"] == issued, "début d’horizon incorrect")
            if window["status"] != "complete":
                check(not window["samples"] and window["first_limit_at_samples"] is None, "faux calcul en lacune")
                continue
            check(report["forecast_method"] == "previous_utc_day_received/v1", "prévision inconnue")
            check(window["samples"][-1]["utc_ms"] == window["end_utc_ms"], "couverture tronquée")
            check(window["forecast_sha256"] and window["model"]["boundaries_sha256"], "provenance absente")
            variants_by_horizon[window["variant"], window["end_utc_ms"]] = window
            for sample in window["samples"]:
                max_mass_error = max(max_mass_error, abs(sample["balance_error_kg"]))
                if window["variant"] == "nominal":
                    target = truth[sample["utc_ms"]]
                    pressure_error = max(pressure_error, abs(sample["outlet_pressure_pa_abs"] - target["hidden_outlet_pa_abs"]))
            if window["variant"] == "nominal":
                expected = next((at for at in range(issued, window["end_utc_ms"] + 1, MINUTE_MS)
                                 if truth[at]["hidden_outlet_pa_abs"] < case["minimum_outlet_pressure_pa_abs"]), None)
                limit = window["first_limit_at_samples"]
                check((limit is None) == (expected is None), f"franchissement mal classé à {issued}")
                if limit:
                    nominal_limits += 1
                    max_limit_lag_ms = max(max_limit_lag_ms, abs(limit["upper_utc_ms"] - expected))
                    check(limit["upper_utc_ms"] - limit["lower_utc_ms"] <= MINUTE_MS, "encadrement trop large")
        for variant, horizon in variants_by_horizon:
            if variant == "stress":
                stress = variants_by_horizon[variant, horizon]
                nominal = variants_by_horizon["nominal", horizon]
                check(stress["model"]["boundaries_sha256"] != nominal["model"]["boundaries_sha256"], "mêmes conditions limites")
                check(stress["samples"][-1]["outlet_flow_kg_s"] > nominal["samples"][-1]["outlet_flow_kg_s"], "variante sans effet sur débit")
                check(stress["samples"][-1]["outlet_pressure_pa_abs"] < nominal["samples"][-1]["outlet_pressure_pa_abs"], "variante sans effet sur pression")
                nominal_limit = nominal["first_limit_at_samples"]
                stress_limit = stress["first_limit_at_samples"]
                earlier_stress_limits += bool(stress_limit and (not nominal_limit or stress_limit["upper_utc_ms"] < nominal_limit["upper_utc_ms"]))
    expected_windows = acceptance["valid_calculated_windows"] + (
        acceptance["expired_catch_up_cycles"] * len(case["variants"]) * len(case["horizons_minutes"])
    )
    check(status["complete"] == expected_windows, "nombre de fenêtres du témoin continu")
    check(pressure_error <= acceptance["max_nominal_outlet_absolute_error_pa"], "écart hydraulique excessif")
    check(max_mass_error <= acceptance["max_mass_balance_absolute_error_kg"], "bilan de masse excessif")
    check(demand_error <= acceptance["max_nominal_forecast_demand_absolute_error_kg_s"], "débit périodique différent")
    check(max_limit_lag_ms <= acceptance["first_limit_error_max_accepted_step_s"] * 1000, "décalage du franchissement excessif")
    check(nominal_limits > 0 and earlier_stress_limits > 0, "banc de franchissement sans événement")
    return {"statuses": status, "pressure_max_abs_error_pa": pressure_error,
            "demand_max_abs_error_kg_s": demand_error, "mass_balance_max_abs_kg": max_mass_error,
            "first_limit_max_abs_time_error_ms": max_limit_lag_ms,
            "nominal_limits_confirmed": nominal_limits, "earlier_stress_limits": earlier_stress_limits}


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("binary", type=Path)
    arg.add_argument("protocol", type=Path)
    arg.add_argument("observations", type=Path)
    arg.add_argument("truth", type=Path)
    arg.add_argument("output", type=Path)
    options = arg.parse_args()
    protocol = load(options.protocol)
    case, acceptance = protocol["cycle"], protocol["acceptance"]
    observations = load(options.observations)
    truth = {point["utc_ms"]: point for point in load(options.truth)["points"]}
    output = options.output
    output.mkdir()
    start, end = case["start_utc_ms"], case["end_utc_ms"]
    interruption, restart = case["outage_after_utc_ms"], case["resume_at_utc_ms"]
    continuous_dir = output / "continuous"
    recovered_dir = output / "recovered"
    run = lambda directory, *args, **kwargs: call(options.binary.resolve(), options.observations, directory, *args, **kwargs)
    timings = {"continuous": run(continuous_dir, end), "before_failure": run(recovered_dir, interruption)}
    original = reports(continuous_dir)
    check(len(original) == acceptance["cycles"], "nombre de cycles continu inattendu")
    first_plan = original[start]["windows"][0]
    approved = recovered_dir / "approved-plan.json"
    write(approved, {"status": "approved", "issued_utc_ms": start,
                     "variant": first_plan["variant"], "forecast_sha256": first_plan["forecast_sha256"],
                     "network_model": first_plan["model"]})
    saved_plan_hash = digest(approved)
    committed = {path.name: digest(path) for path in (recovered_dir / "cycles").glob("*.json")}
    interrupted_file = recovered_dir / "cycles" / ".tmp-interruption-simulee"
    interrupted_file.write_text('{"json_incomplet":', encoding="utf-8")
    timings["restart"] = run(recovered_dir, end, restart)
    timings["retry"] = run(recovered_dir, end, restart)
    recovered = reports(recovered_dir)
    check(len(recovered) == len(original), "reprise incomplète")
    check(timings["restart"]["restored_utc_ms"] == interruption, "mauvais checkpoint de reprise")
    check(timings["retry"]["published"] == 0, "réécriture lors d’une relance")
    check(digest(approved) == saved_plan_hash, "plan approuvé écrasé")
    for name, old_hash in committed.items():
        check(digest(recovered_dir / "cycles" / name) == old_hash, "cycle déjà publié écrasé")
    skipped = []
    skipped_expected = {at for at in original if interruption < at < restart - case["max_catch_up_age_ms"]}
    compare = {"elapsed_ms", "processed_at_utc_ms", "state_valid_at_processing"}
    for instant, report in recovered.items():
        if instant in skipped_expected:
            check(all(w["status"] == "catch_up_expired" and not w["samples"] for w in report["windows"]), "rattrapage périmé masqué")
            skipped.append(instant)
        else:
            check({k: v for k, v in report.items() if k not in compare}
                  == {k: v for k, v in original[instant].items() if k not in compare}, "divergence à la reprise")
    check(len(skipped) == acceptance["expired_catch_up_cycles"], "créneaux périmés inexacts")
    expired_inputs = [at for at, report in recovered.items() if report["windows"][0]["status"] in {"state_expired", "state_unavailable"}]
    check(len(expired_inputs) == acceptance["expired_or_missing_input_cycles"], "lacunes non identifiées")
    degraded = recovered[expired_inputs[0] - MINUTE_MS]
    check(degraded["estimate"]["pressure_age_ms"] == acceptance["maximum_age_ms_valid"]
          and degraded["confidence"] == "degraded" and degraded["state_valid_at_processing"],
          "état historique admissible mal classé")
    check(sum(w["status"] == "complete" for report in recovered.values() for w in report["windows"])
          == acceptance["valid_calculated_windows"], "mauvaise couverture après reprise")
    check(all(value["cycle_wall_ms_max"] < case["max_cycle_wall_ms"] for value in timings.values()), "budget de bout en bout dépassé")
    check(all(report["forecast"][0]["latest_received_utc_ms"] <= at for at, report in recovered.items() if report["forecast"]), "historique inaccessible")

    revised_obs = output / "observations-revised.json"
    changed_at = start + 2 * MINUTE_MS
    source = next(event for event in observations["events"] if event["sensor"] == "demand" and event["measured_utc_ms"] == changed_at - DAY_MS)
    revised = dict(source, id="d04-late-demand-revision", revision=source["revision"] + 1,
                   received_utc_ms=start + 1, value=source["value"] + 0.1)
    changed_future = [dict(event, value=event["value"] + 0.5)
                      if event["sensor"] == "demand" and event["measured_utc_ms"] == start + 3 * MINUTE_MS else event
                      for event in observations["events"]]
    write(revised_obs, {**observations, "events": changed_future + [revised]})
    timings["late_revision"] = call(options.binary.resolve(), revised_obs, output / "late", start + MINUTE_MS)
    corrected = reports(output / "late")
    check(corrected[start]["forecast"] == original[start]["forecast"] and corrected[start]["windows"] == original[start]["windows"], "fuite d’une révision ou d’une observation future")
    first_after = corrected[start + MINUTE_MS]["forecast"][0]
    check(first_after["withdrawal_event_id"] == revised["id"] and first_after["withdrawal_kg_s"] == revised["value"], "révision disponible ignorée")
    check(corrected[start + MINUTE_MS]["windows"][0]["forecast_sha256"] != original[start + MINUTE_MS]["windows"][0]["forecast_sha256"], "version de prévision inchangée")
    rejected = call(options.binary.resolve(), revised_obs, recovered_dir, end, success=False)
    check(digest(approved) == saved_plan_hash, "plan approuvé modifié par la révision")

    timings["budget_zero"] = run(output / "budget", start, "--budget-ms=0")
    budget = reports(output / "budget")[start]
    check(budget["budget_exceeded"] and all(w["status"] == "budget_exceeded" and not w["samples"] for w in budget["windows"]), "échec de budget masqué")
    # This additional diagnostic exercises the cooperative stop inside a real solve.
    timings["budget_during_solve"] = run(output / "budget-during-solve", start, "--budget-ms=20")
    limited = reports(output / "budget-during-solve")[start]
    discarded = [w for w in limited["windows"] if w["status"] == "budget_exceeded"]
    check(limited["budget_exceeded"] and discarded and all(not w["samples"] for w in discarded),
          "fenêtre partielle diffusée comme résultat après expiration")
    stopped_during_solve = any(w["reason"] == "budget épuisé pendant la résolution" for w in discarded)
    metrics = scored_windows(original, observations, truth, case, acceptance)
    metrics.update({"timings": timings, "catch_up_expired_utc_ms": skipped, "input_unavailable_utc_ms": expired_inputs,
                    "approved_plan_sha256": saved_plan_hash, "incompatible_resume_error": rejected,
                    "protocol_sha256": digest(options.protocol), "truth_sha256": digest(options.truth),
                    "observations_sha256": digest(options.observations), "restart_verified": True,
                    "late_revision_causality_verified": True, "budget_failure_verified": True,
                    "budget_stopped_during_solve": stopped_during_solve,
                    "temporary_uncommitted_report_ignored": True})
    write(output / "score.json", metrics)
    print(json.dumps(metrics, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
