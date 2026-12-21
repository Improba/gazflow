"""Paired offline R14 replay. Neither executable receives annotations."""
import argparse
import math
from pathlib import Path
import random
import subprocess

from audit_losses import ARITHMETIC_TOLERANCE, balance, loss_decision
from clock_r14 import (HERE, LOSS, UNAVAILABLE, WITH_DESERIALIZE, digest, encode, freeze, inputs, load,
                       require, within)
from score import campaign

PROTOCOL = HERE / "docs/testing/r14-inventaires.json"
FROZEN = "d059328d10b6b37e992cfa866da67dda2a4f61583f50e38b137b0bda441d588f"
INDEPENDENT = "gazflow-r14-independent-inventory/v1"
SECTIONS = ("amont", "milieu", "aval")


def simulation(case, thresholds, bounds):
    """New trajectory per seed. Propagate the extra withdrawal through all downstream flows."""
    rng = random.Random(case["seed"])
    scale = {"stable": 0.1, "transition": 1.0, "pointe": 2.0}[case["regime"]]
    cadence = thresholds["cadence_ms"]
    stocks = {section: rng.uniform(95_000, 155_000) for section in SECTIONS}
    phase = rng.uniform(-math.pi, math.pi)
    flow = rng.uniform(10, 15)
    frames, events = [], []
    cycle_gap = case.get("cycle_gap", [-1, -1])
    if "cycle_gap" in case:
        events.append({"kind": UNAVAILABLE, "place": "cycle",
                       "start_utc_ms": cycle_gap[0]*cadence, "end_utc_ms": cycle_gap[1]*cadence})
    if "loss" in case:
        section, start, end, _ = case["loss"]
        events.append({"kind": LOSS, "place": section, "start_utc_ms": start*cadence,
                       "end_utc_ms": end*cadence})
    # Section outages are nested within the same unavailability episode as the cycle gap.
    if "section_gap" in case:
        require(all(within(t, cycle_gap) for t in case["section_gap"][1:]), "lacune indépendante")

    def measured(value, bound):
        return {"value": value + rng.uniform(-bound, bound), "bound": bound}

    for tick in range(case["samples"]):
        def perturbation(key, name):
            where, start, end, size = case.get(key, (None, -1, -1, 0))
            return size if name == where and start <= tick <= end else 0

        wave = math.sin(phase + tick/5)
        inflow = flow + scale * wave
        sections = {}
        for position, name in enumerate(SECTIONS):
            change = scale * (0.25 * math.cos(phase + tick/4 + position) + rng.uniform(-0.15, 0.15))
            stocks[name] += change * cadence / 1000
            outflow = inflow - change - perturbation("loss", name)
            sample = {
                "inflow_kg_s": measured(inflow, bounds["flow_kg_s"]),
                "outflow_kg_s": measured(outflow + perturbation("bias", name), bounds["flow_kg_s"]),
                "linepack_kg": measured(stocks[name], bounds["linepack_kg"]),
            }
            if "stock_bound_kg" in case:
                sample["linepack_kg"]["bound"] = case["stock_bound_kg"]
            hidden, start, end = case.get("section_gap", (None, -1, -1))
            sections[name] = None if hidden == name and start <= tick <= end else sample
            inflow = outflow
        pressure = 6_000_000 + 100 * scale * wave
        frames.append({
            "utc_ms": tick*cadence, "sections": sections,
            "pressure_a": measured(pressure, bounds["pressure_pa"]),
            "pressure_b": measured(pressure, bounds["pressure_pa"]),
            "cycle": None if within(tick, cycle_gap) else {
                "issued_utc_ms": (tick-1)*cadence, "outlet_pressure_pa_abs": pressure},
        })
    return ({"id": case["id"], "frames": frames},
            {"id": case["id"], "regime": case["regime"], "normal_only": not events,
             "events": events})


def datasets():
    clock, base = freeze(HERE)
    require(digest(PROTOCOL) == FROZEN, "protocole R14 indépendant différent")
    frozen = load(PROTOCOL)
    require(digest(HERE / "docs/testing/r14-horloge.json") == frozen["clock_sha256"]
            and digest(Path(__file__).with_name("score.py")) == frozen["score_sha256"],
            "témoin ou scoreur D05 modifié")
    cases = frozen["scenarios"]["holdout"]
    for field in ("seed", "id"):
        historical = {case[field] for group in base["scenarios"].values() for case in group}
        new = {case[field] for case in cases}
        require(len(new) == len(cases) and new.isdisjoint(historical), "trajectoire réutilisée")
    controls = inputs(clock, base)
    yield ("clock", clock["scenarios"], controls["observations"], controls["truth"], base)
    pairs = [simulation(case, base["thresholds"], base["measurement_bounds"]) for case in cases]
    yield ("holdout", cases, {"schema_version": "gazflow-incidents-observations/v1",
                             "runs": [obs for obs, _ in pairs]},
           {"schema_version": "gazflow-incidents-truth/v1", "runs": [truth for _, truth in pairs]},
           base)


def check_mass(run, baseline, candidate, policy):
    previous = {}
    streak = dict.fromkeys(run["frames"][0]["sections"], 0)
    for frame, old, new in zip(run["frames"], baseline["assessments"],
                               candidate["assessments"], strict=True):
        for key in ("utc_ms", "missing_inputs", "pressure_observable", "pressure_disagreement_pa"):
            require(old[key] == new[key], f"{key} modifié")
        other = [[a for a in row["alarms"] if a["kind"] != LOSS] for row in (old, new)]
        require(other[0] == other[1], "les autres alarmes ont changé")
        masses = {name: balance(current, previous.get(name), policy["cadence_ms"]/1000)
                  for name, current in sorted(frame["sections"].items())}
        previous = frame["sections"]
        require(new["unobservable_sections"] == [s for s, m in masses.items() if not m]
                and set(new["balances"]) == {s for s, m in masses.items() if m},
                "observabilité incorrecte")
        for name, value in new["balances"].items():
            for key, field in (("r", "residual_kg_s"), ("b", "half_width_kg_s")):
                require(math.isclose(masses[name][key], value[field], rel_tol=0,
                                     abs_tol=ARITHMETIC_TOLERANCE), "bilan incorrect")
        location = loss_decision(masses, streak, policy["balance_guard_kg_s"],
                                 policy["confirmation_samples"])
        losses = [a["location"] for a in new["alarms"] if a["kind"] == LOSS]
        require(losses == ([location] if location else []), "décision ou localisation incorrecte")


def replay(command, observations, thresholds, target):
    output = subprocess.check_output([*command, observations, thresholds], timeout=30)
    target.write_bytes(output)
    result = load(target)
    expected = ("gazflow-r14-independent-diagnoses/v1" if len(command) == 1
                else "gazflow-incidents-diagnoses/v1")
    require(result["schema_version"] == expected
            and result["observations_sha256"] == digest(observations)
            and result["thresholds_sha256"] == digest(thresholds), "diagnostic non lié aux entrées")
    return result


def compare(folder, cases, observations, truth, base, binaries):
    folder.mkdir()
    thresholds = folder / "thresholds.json"
    thresholds.write_bytes(encode(base["thresholds"]))
    before, after = folder / "d05.json", folder / "r14.json"
    before.write_bytes(encode(observations))
    independent = {**observations, "schema_version": INDEPENDENT}
    after.write_bytes(encode(independent))
    truth_path = folder / "truth.json"
    truth_path.write_bytes(encode(truth))
    seals = {file: digest(file) for file in (before, after, thresholds, truth_path)}
    old = replay([binaries[0], "replay"], before, thresholds, folder / "d05.out")
    new = replay([binaries[1]], after, thresholds, folder / "r14.out")
    prefix = folder / "prefix.json"
    half = [{**run, "frames": run["frames"][:len(run["frames"])//2]} for run in independent["runs"]]
    prefix.write_bytes(encode({**independent, "runs": half}))
    past = replay([binaries[1]], prefix, thresholds, folder / "prefix.out")
    for run, a, b, p in zip(observations["runs"], old["runs"], new["runs"], past["runs"], strict=True):
        require(run["id"] == a["id"] == b["id"] == p["id"]
                and p["assessments"] == b["assessments"][:len(run["frames"])//2],
                "préfixe ou ordre de trajectoire modifié")
        check_mass(run, a, b, base["thresholds"])
    require(all(digest(file) == seal for file, seal in seals.items()), "entrée modifiée")
    protocol = {"scenarios": {"group": cases}, "thresholds": base["thresholds"]}
    summary = {}
    limit = base["scoring"]["gates"]["observable_loss_events_max_delay_ms"]

    def metrics(loss):
        delays = loss["delays_ms"]
        return {
            "loss": loss,
            "max_delay_from_interval_start_ms": (
                delays["max"] + base["thresholds"]["cadence_ms"] if delays else None
            ),
            "delay_ok_detected": bool(delays and delays["max"] <= limit),
            "no_false_alarm": loss["false_alarm_events"] == 0,
        }

    for name, result in (("d05", old), ("r14", new)):
        # Only the envelope differs. Feed the original D05 scorer, preserving raw evidence.
        report = campaign(protocol, load(truth_path),
                          {**result, "schema_version": "gazflow-incidents-diagnoses/v1"})
        if folder.name == "clock":
            # Never pool the two design controls. D05 uses the control id as its regime.
            del report["total"]
            summary[name] = {key: metrics(values[LOSS])
                             for key, values in report["by_regime"].items()}
        else:
            summary[name] = metrics(report["total"][LOSS])
            detections = [item["kinds"][LOSS]["detected"] for item in report["runs"]
                          if item["id"] in {"i38-01", "i38-02", "i38-03"}]
            summary[name]["cycle_only_gate"] = len(detections) == 3 and all(
                len(hits) == 1 and hits[0]["delay_ms"] <= limit and hits[0]["candidate_includes_truth"]
                for hits in detections)
        (folder / f"{name}-score.json").write_bytes(encode(report))
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    args.folder.mkdir(mode=0o700)
    binaries = [args.baseline.resolve(), args.candidate.resolve()]
    fingerprints = [digest(file) for file in binaries]
    result = {name: compare(args.folder / name, cases, obs, truth, base, binaries)
              for name, cases, obs, truth, base in datasets()}
    require(fingerprints == [digest(file) for file in binaries], "exécutable modifié")
    (args.folder / "summary.json").write_bytes(encode(result))
    index = {"summary_sha256": digest(args.folder / "summary.json"),
             "incidents_sha256": WITH_DESERIALIZE, "protocol_sha256": FROZEN, "binaries_sha256": fingerprints,
             "files": {str(file.relative_to(args.folder)): digest(file)
                       for file in args.folder.glob("*/*")}}
    (args.folder / "index.json").write_bytes(encode(index))
    print(encode(result).decode(), end="")


if __name__ == "__main__":
    main()
