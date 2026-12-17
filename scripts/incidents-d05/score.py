#!/usr/bin/env python3
"""Score committed diagnostics with separate annotations; label gaps without censoring misses."""
import argparse
import json
from pathlib import Path
from statistics import median

from generate import digest, encode

KINDS = ("instrument_drift", "unavailable", "simulated_loss")


def ratio(count, total):
    return count / total if total else None


def episodes(frames, kind, cadence):
    alarms = []
    for frame in frames:
        match = next((alarm for alarm in frame["alarms"] if alarm["kind"] == kind), None)
        if match is None:
            continue
        at = frame["utc_ms"]
        if alarms and alarms[-1]["last_utc_ms"] + cadence == at:
            alarms[-1]["last_utc_ms"] = at
        else:
            alarms.append({"first_utc_ms": at, "last_utc_ms": at, "location": match["location"]})
    return alarms


def match_episodes(annotations, alarms):
    remaining = set(range(len(annotations)))
    matches = []
    unmatched = []
    for alarm in alarms:
        at = alarm["first_utc_ms"]
        eligible = [
            index for index in sorted(remaining)
            if annotations[index]["start_utc_ms"] <= at <= annotations[index]["end_utc_ms"]
        ]
        if eligible:
            index = eligible[0]
            remaining.remove(index)
            matches.append((annotations[index], alarm))
        else:
            unmatched.append(alarm)
    return matches, unmatched, [annotations[index] for index in sorted(remaining)]


def observable(frame, kind, place):
    if kind == "simulated_loss":
        return place in frame["balances"]
    if kind == "instrument_drift":
        return frame["pressure_observable"]
    return True


def unobservable_intervals(frames, cadence):
    quantities = {"pressure_pair", *frames[0]["unobservable_sections"], *frames[0]["balances"]}
    gaps = {}
    for channel in sorted(quantities):
        intervals = []
        for frame in frames:
            unavailable = (not frame["pressure_observable"] if channel == "pressure_pair"
                           else channel in frame["unobservable_sections"])
            if unavailable:
                at = frame["utc_ms"]
                if intervals and intervals[-1]["through_utc_ms"] + cadence == at:
                    intervals[-1]["through_utc_ms"] = at
                    intervals[-1]["samples"] += 1
                else:
                    intervals.append({"start_utc_ms": at, "through_utc_ms": at, "samples": 1})
        gaps[channel] = intervals
    return gaps


def score_run(truth, run, cadence):
    frames = run["assessments"]
    if not frames or any(b["utc_ms"] - a["utc_ms"] != cadence for a, b in zip(frames, frames[1:])):
        raise ValueError(f"rejeu sans grille valide : {run['id']}")
    result = {"id": run["id"], "regime": truth["regime"],
              "normal_only": truth["normal_only"], "frames": len(frames),
              "unobservable": unobservable_intervals(frames, cadence), "kinds": {}}
    for kind in KINDS:
        annotations = sorted(
            (note for note in truth["events"] if note["kind"] == kind),
            key=lambda note: note["start_utc_ms"],
        )
        matches, false_alarms, misses = match_episodes(annotations, episodes(frames, kind, cadence))
        detected = []
        for note, alarm in matches:
            location = alarm["location"]
            detected.append({
                "annotation": note, "alarm": alarm,
                "delay_ms": alarm["first_utc_ms"] - note["start_utc_ms"],
                "candidate_includes_truth": note["place"] in location["candidates"]
                if location else None,
                "correct_unique": location["resolved"] == note["place"] if location else None,
            })
        missed = []
        for note in misses:
            observable_frames = sum(
                observable(frame, kind, note["place"]) for frame in frames
                if note["start_utc_ms"] <= frame["utc_ms"] <= note["end_utc_ms"]
            )
            missed.append({**note, "observable_frames": observable_frames})
        negative = [
            frame for frame in frames
            if not any(note["start_utc_ms"] <= frame["utc_ms"] <= note["end_utc_ms"]
                       for note in annotations)
        ]
        result["kinds"][kind] = {
            "detected": detected, "missed": missed, "false_alarms": false_alarms,
            "negative_frames": len(negative),
            "false_alarm_frames": sum(
                any(alarm["kind"] == kind for alarm in frame["alarms"])
                for frame in negative
            ),
        }
    return result


def summarize(runs, kind):
    scores = [run["kinds"][kind] for run in runs]
    detected = [item for score in scores for item in score["detected"]]
    missed = [item for score in scores for item in score["missed"]]
    delays = [item["delay_ms"] for item in detected]
    false = sum(len(score["false_alarms"]) for score in scores)
    false_frames = sum(score["false_alarm_frames"] for score in scores)
    locations = [item for item in detected if item["candidate_includes_truth"] is not None]
    coverage = sum(item["candidate_includes_truth"] for item in locations)
    unique = sum(item["correct_unique"] for item in locations)
    normal_runs = [run for run in runs if run["normal_only"]]
    return {
        "runs": len(runs), "frames": sum(run["frames"] for run in runs),
        "true_events": len(detected) + len(missed),
        "detected_events": len(detected), "missed_events": len(missed),
        "missed_fully_unobservable": sum(not item["observable_frames"] for item in missed),
        "false_alarm_events": false, "false_alarm_frames": false_frames,
        "negative_frames": sum(score["negative_frames"] for score in scores),
        "false_positive_frame_rate": ratio(
            false_frames, sum(score["negative_frames"] for score in scores)),
        "normal_run_false_alarm_events": sum(
            len(run["kinds"][kind]["false_alarms"]) for run in normal_runs),
        "normal_run_false_alarm_frame_fraction": ratio(
            sum(run["kinds"][kind]["false_alarm_frames"] for run in normal_runs),
            sum(run["frames"] for run in normal_runs),
        ),
        "precision": ratio(len(detected), len(detected) + false),
        "recall": ratio(len(detected), len(detected) + len(missed)),
        "delays_ms": {"min": min(delays), "median": median(delays), "max": max(delays)}
        if delays else None,
        "locations": {
            "evaluated": len(locations), "correct_unique": unique,
            "ambiguous": sum(item["alarm"]["location"]["resolved"] is None for item in locations),
            "candidate_coverage": ratio(coverage, len(locations)),
            "candidate_sizes": [len(item["alarm"]["location"]["candidates"]) for item in locations],
        },
    }


def campaign(protocol, truth, diagnoses):
    if (truth["schema_version"] != "gazflow-incidents-truth/v1"
            or diagnoses["schema_version"] != "gazflow-incidents-diagnoses/v1"):
        raise ValueError("schéma de rejeu ou vérité non reconnu")
    sources = {run["id"]: run for run in truth["runs"]}
    results = {run["id"]: run for run in diagnoses["runs"]}
    if (sources.keys() != results.keys() or len(sources) != len(truth["runs"])
            or len(results) != len(diagnoses["runs"])):
        raise ValueError("identifiants de rejeu incompatibles ou dupliqués")
    grids = [{case["id"]: case["samples"] for case in group}
             for group in protocol["scenarios"].values()]
    matches = [grid for grid in grids if grid.keys() == sources.keys()]
    if not sources or len(matches) != 1:
        raise ValueError("les rejeux ne forment pas une partition du protocole")
    cadence = protocol["thresholds"]["cadence_ms"]
    for run_id, count in matches[0].items():
        frames = results[run_id]["assessments"]
        if len(frames) != count or any(
                type(frame["utc_ms"]) is not int or frame["utc_ms"] != index * cadence
                for index, frame in enumerate(frames)):
            raise ValueError(f"grille différente du protocole pour {run_id}")
    runs = [score_run(sources[run_id], results[run_id], cadence)
            for run_id in sorted(sources)]
    total = {kind: summarize(runs, kind) for kind in KINDS}
    by_regime = {
        regime: {kind: summarize([run for run in runs if run["regime"] == regime], kind)
                 for kind in KINDS}
        for regime in sorted({run["regime"] for run in runs})
    }
    return {"runs": runs, "total": total, "by_regime": by_regime}


def gates(report, limits):
    total = report["total"]
    loss, drift, availability = (total[kind] for kind in
                                  ("simulated_loss", "instrument_drift", "unavailable"))
    def delay(score):
        return (score["delays_ms"] or {}).get("max", float("inf"))

    return {
        "normal_false_alarm_limit": sum(item["normal_run_false_alarm_events"]
                                        for item in total.values())
        <= limits["false_alarm_events_on_normal_runs_max"],
        "loss_detection": loss["detected_events"] >= limits["observable_loss_events_detected_min"],
        "loss_delay": delay(loss) <= limits["observable_loss_events_max_delay_ms"],
        "instrument_drift_detection": drift["detected_events"] >= limits["drift_events_detected_min"],
        "instrument_drift_delay": delay(drift) <= limits["drift_events_max_delay_ms"],
        "unavailability_detection": availability["detected_events"]
        >= limits["unavailability_events_detected_min"],
        "unavailability_delay": delay(availability) <= limits["unavailability_events_max_delay_ms"],
        "correct_loss_localization": loss["locations"]["correct_unique"]
        >= limits["successful_loss_localizations_min"],
        "loss_candidate_coverage": (loss["locations"]["candidate_coverage"] or 0)
        >= limits["loss_location_candidate_coverage_min"],
    }


def verify_holdout(manifest_path, protocol_path, truth_path, diagnoses):
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    files = manifest["files"]
    if (digest(protocol_path) != manifest["protocol_sha256"]
            or digest(truth_path) != files["holdout-truth.json"]
            or diagnoses["observations_sha256"] != files["holdout-observations.json"]
            or diagnoses["thresholds_sha256"] != files["thresholds.json"]):
        raise ValueError("configuration ou archives différentes du jeu réservé figé")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("protocol", type=Path)
    parser.add_argument("truth", type=Path)
    parser.add_argument("diagnoses", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--holdout", type=Path, metavar="EMPREINTES_FIXÉES")
    args = parser.parse_args()
    protocol = json.loads(args.protocol.read_text(encoding="utf-8"))
    diagnoses = json.loads(args.diagnoses.read_text(encoding="utf-8"))
    if args.holdout:
        verify_holdout(args.holdout, args.protocol, args.truth, diagnoses)
    report = campaign(protocol, json.loads(args.truth.read_text(encoding="utf-8")), diagnoses)
    report["input_sha256"] = {
        "protocol": digest(args.protocol), "truth": digest(args.truth),
        "diagnoses": digest(args.diagnoses),
    }
    if args.holdout:
        report["gates"] = gates(report, protocol["scoring"]["gates"])
    encode(args.report, report)
    if args.holdout and not all(report["gates"].values()):
        raise SystemExit("un ou plusieurs critères du banc réservé ne sont pas atteints")


if __name__ == "__main__":
    main()
