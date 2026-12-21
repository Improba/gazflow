"""Recompute D05 scores without mixing the clock controls and the holdout."""
from math import isclose
import re

from clock_r14 import FREEZE, WITH_DESERIALIZE, LOSS, UNAVAILABLE, digest, encode, inputs, load, require, within
from score import campaign, summarize
from audit_losses import ARITHMETIC_TOLERANCE, balance


def check_pieces(root, frozen, protocol):
    index = load(root / "index.json")
    require(index["protocol_sha256"] == FREEZE and re.fullmatch("[a-f0-9]{64}", index["binary_sha256"]),
            "identité de rejeu absente")
    # Older indices predate source metadata and retain their original format.
    if "incidents_sha256" in index:
        require(index["incidents_sha256"] == WITH_DESERIALIZE, "source de rejeu différente")
    data = inputs(frozen, protocol)
    expected = {key + ".json" for key in data}
    runs = {"observations", "prefix", *frozen["reject"]}
    expected.update(key+suffix for key in runs for suffix in (".out",".err"))
    require(set(index["sha256"]) == expected and set(index["returncodes"]) == runs
            and {p.name for p in root.iterdir()} == expected | {"index.json"}, "pièces R14 incomplètes")
    for name in expected:
        require(digest(root/name) == index["sha256"][name], "pièce modifiée " + name)
    for name, obj in data.items():
        require((root/(name+".json")).read_bytes() == encode(obj), "entrée incompatible " + name)
    for key in frozen["reject"]:
        diagnostic = ("horloge ou sections du rejeu incohérentes" if key in ("duplicate_time", "missing_step")
                      else "observations ou prévision nominale invalides")
        require(index["returncodes"][key] == 1 and diagnostic in (root/(key+".err")).read_text()
                and (root/(key+".out")).stat().st_size == 0, "refus non démontré " + key)
    for key in ("observations", "prefix"):
        require(index["returncodes"][key] == 0 and not (root/(key+".err")).read_bytes(), "échec de rejeu")
        results = load(root/(key+".out"))
        require(results["schema_version"] == "gazflow-incidents-diagnoses/v1"
                and results["observations_sha256"] == index["sha256"][key+".json"]
                and results["thresholds_sha256"] == index["sha256"]["thresholds.json"],
                "empreinte annoncée par le détecteur différente")
    return index, data, load(root/"observations.out"), load(root/"prefix.out")


def check_frames(case, raw, rows, cadence):
    expected = case["expected"]
    loss_at = {}
    for step, (reading, frame) in enumerate(zip(raw, rows, strict=True)):
        missing = within(step, expected["pressure_gap"])
        absent = any(within(step, interval) for interval in expected["section_gaps"])
        require(frame["utc_ms"] == reading["utc_ms"] == step*cadence
                and frame["missing_inputs"] == (["cycle"] if missing else [])
                and frame["pressure_observable"] is (not missing)
                and frame["pressure_disagreement_pa"] == (None if missing else 0)
                and frame["unobservable_sections"] == (["amont","aval"] if absent else [])
                and set(frame["balances"]) == (set() if absent else {"amont","aval"}),
                f"horloge ou observabilité au pas {step}")
        for section, saved in frame["balances"].items():
            value = balance(reading["sections"][section], raw[step-1]["sections"][section], cadence/1000)
            for field, numeric in (("residual_kg_s","r"), ("half_width_kg_s","b")):
                require(isclose(saved[field], value[numeric], rel_tol=0, abs_tol=ARITHMETIC_TOLERANCE),
                        f"bilan {section} au pas {step}")
        alarms = []
        if within(step, expected["availability_alarm"]):
            alarms.append({"kind":UNAVAILABLE, "location":None})
        if any(within(step, interval) for interval in expected["loss_episodes"]):
            ambiguous = step < expected["first_unique"]
            alarms.append({"kind":LOSS, "location":{
                "candidates":["amont","aval"] if ambiguous else ["aval"],
                "resolved":None if ambiguous else "aval"}})
        require(frame["alarms"] == alarms, f"émission ou attribution au pas {step}")
        for alarm in frame["alarms"]:
            if alarm["kind"] == LOSS:
                loss_at[frame["utc_ms"]] = alarm["location"]
    return loss_at


def resolution(detection, loss_at, cadence):
    # Limit the lookup to the matched episode, even if a later alarm resolves.
    alarm, event = detection["alarm"], detection["annotation"]
    end = min(event["end_utc_ms"], alarm["last_utc_ms"])
    for stamp in range(alarm["first_utc_ms"], end+1, cadence):
        where = loss_at.get(stamp)
        if where is None:
            break
        if where["resolved"] == event["place"]:
            return stamp
    return None


def check_scores(frozen, protocol, data, full, prefix):
    first = full["runs"][0]
    count = len(data["prefix"]["runs"][0]["frames"])
    require(prefix["runs"] == [{"id":first["id"], "assessments":first["assessments"][:count]}],
            "le futur change le préfixe")
    groups = frozen["scenarios"]
    grid = {"thresholds":protocol["thresholds"], "scenarios":{"clock":groups}}
    cadence = frozen["clock"]["cadence_ms"]
    scored = campaign(grid, data["truth"], full)
    cases = {}
    for case, source, answer, row in zip(groups, data["observations"]["runs"], full["runs"], scored["runs"], strict=True):
        expected = case["expected"]
        require(answer["id"] == source["id"] == case["id"] == row["id"], "trajectoires confondues")
        loss_at = check_frames(case, source["frames"], answer["assessments"], cadence)
        observed = summarize([row], LOSS)
        require(all(observed[k] == expected[k] for k in ("precision", "recall", "missed_fully_unobservable",
                "false_alarm_events", "false_alarm_frames", "negative_frames")), "score R14 incompatible")
        item, = row["kinds"][LOSS]["detected"]
        first = item["alarm"]["first_utc_ms"]
        unique = resolution(item, loss_at, cadence)
        delay = item["delay_ms"]
        require(unique == expected["first_unique"]*cadence and unique-first == expected["resolution_after_alarm_ms"]
                and delay == expected["detection_delay_ms"], "détection ou résolution incompatible")
        availability = summarize([row], UNAVAILABLE)
        require(availability["precision"] == availability["recall"] == 1
                and availability["delays_ms"]["max"] == cadence, "indisponibilité non reconnue")
        cases[case["id"]] = {
            "frames":row["frames"], "loss":observed, "outage":availability, "unobservable":row["unobservable"],
            "loss_events":row["kinds"][LOSS], "first_unique_utc_ms":unique,
            "resolution_after_alarm_ms":unique-first,
            "resolution_after_onset_ms":unique-item["annotation"]["start_utc_ms"],
            "above_historical_delay":delay > protocol["scoring"]["gates"]["observable_loss_events_max_delay_ms"]}
    return cases


def verify(root, frozen, protocol):
    index, data, full, prefix = check_pieces(root, frozen, protocol)
    cases = check_scores(frozen, protocol, data, full, prefix)
    return {"schema":"gazflow-r14-check/v1", "origin":frozen["origin"], "protocol_sha256":FREEZE,
            "binary_sha256":index["binary_sha256"], "evidence_sha256":digest(root/"index.json"),
            "rejected":frozen["reject"], "cases":cases}
