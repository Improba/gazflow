"""Generate, replay and verify the separate R14 clock and ambiguity controls."""
import argparse
from copy import deepcopy
from hashlib import file_digest, sha256
import json
from pathlib import Path
import subprocess
import sys

FREEZE = "cb3f4dfcef8f1a7c188021c0956745131f603c84b43587efd84f0d3a0d508a37"
HERE = Path(__file__).resolve().parents[2]
LOSS = "simulated_loss"
UNAVAILABLE = "unavailable"


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def digest(path):
    with path.open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


def encode(obj):
    return (json.dumps(obj, sort_keys=True, ensure_ascii=False, allow_nan=False, indent=2) + "\n").encode()


def unique(pairs):
    require(len(pairs) == len(dict(pairs)), "clé répétée")
    return dict(pairs)


def load(path):
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


INCIDENTS = "back/crates/gazflow-study/src/incidents.rs"
WITH_DESERIALIZE = "60d856895e615dc7f04dbfa51832f53377bbb0bfc98b1ae5e09f00208c5020ed"


def verify_incidents(data, original):
    require(sha256(data).hexdigest() == WITH_DESERIALIZE, "source différente " + INCIDENTS)
    for name in (b"Location", b"Alarm", b"Balance", b"Assessment"):
        suffix = b")]\npub struct " + name + b" {"
        marker = b"Serialize, Deserialize" + suffix
        require(data.count(marker) == 1, "type de bilan différent")
        data = data.replace(marker, b"Serialize" + suffix)
    require(sha256(data).hexdigest() == original, "source initiale différente " + INCIDENTS)


def freeze(repo):
    path = HERE / "docs/testing/r14-horloge.json"
    require(digest(path) == FREEZE, "protocole R14 différent")
    frozen = load(path)
    for name, checksum in frozen["sources_sha256"].items():
        if name == INCIDENTS:
            verify_incidents((repo / name).read_bytes(), checksum)
        else:
            require(digest(repo / name) == checksum, "source différente " + name)
    protocol = load(repo / "docs/testing/incidents-d05-protocole.json")
    return frozen, protocol


def within(t, interval):
    return interval[0] <= t <= interval[1]


def make_case(frozen, case, bounds):
    policy = frozen["clock"]
    cadence = policy["cadence_ms"]
    n = frozen["nominal"]

    def measured(value, bound):
        return {"value": value, "bound": bound}

    def annotation(kind, place, interval):
        return {"kind": kind, "place": place, "start_utc_ms": interval[0]*cadence, "end_utc_ms": interval[1]*cadence}

    events = [annotation(LOSS, "aval", interval) for interval in case["loss_intervals_inclusive"]]
    events.append(annotation(UNAVAILABLE, "cycle", case["reference_gap"]))
    frames = []
    for t in range(case["samples"]):
        utc = policy["first_utc_ms"] + t*cadence
        reference = {"issued_utc_ms": utc - policy["reference_lead_ms"],
                     "outlet_pressure_pa_abs": n["pressure_pa_abs"]}
        sections = {}
        for section in frozen["sections"]:
            outlet = n["flow_kg_s"]
            bound = bounds["flow_kg_s"]
            if section == "aval":
                if any(within(t, period) for period in case["loss_intervals_inclusive"]):
                    outlet -= case["loss_kg_s"]
                defect = case.get("outlet_low_bias")
                if defect and within(t, defect["steps"]):
                    outlet += defect["bias_kg_s"]
            uncertainty = case.get("wide_upstream_inlet_bound")
            if section == "amont" and uncertainty and within(t, uncertainty["steps"]):
                bound = uncertainty["bound_kg_s"]
            sections[section] = {
                "inflow_kg_s": measured(n["flow_kg_s"], bound),
                "outflow_kg_s": measured(outlet, bounds["flow_kg_s"]),
                "linepack_kg": measured(n["stock_kg"], bounds["linepack_kg"]),
            }
        frames.append({"utc_ms":utc, "cycle":None if within(t,case["reference_gap"]) else reference,
                       "pressure_a":measured(n["pressure_pa_abs"],bounds["pressure_pa"]),
                       "pressure_b":measured(n["pressure_pa_abs"],bounds["pressure_pa"]),
                       "sections":sections})
    return ({"id":case["id"], "frames":frames},
            {"id":case["id"], "regime":case["id"], "normal_only":False, "events":events})


def inputs(frozen, protocol):
    cases = [make_case(frozen, case, protocol["measurement_bounds"]) for case in frozen["scenarios"]]
    obs = {"schema_version":"gazflow-incidents-observations/v1", "runs":[pair[0] for pair in cases]}
    truth = {"schema_version":"gazflow-incidents-truth/v1", "runs":[pair[1] for pair in cases]}
    alarms = {"thresholds":protocol["thresholds"], "observations":obs, "truth":truth}
    prefix = deepcopy(obs["runs"][0])
    prefix["frames"] = prefix["frames"][:frozen["scenarios"][0]["expected"]["first_unique"]]
    alarms["prefix"] = {**obs, "runs":[prefix]}
    for key in frozen["reject"]:
        invalid = deepcopy(alarms["prefix"])
        frame = invalid["runs"][0]["frames"][-1]
        if key == "duplicate_time":
            frame["utc_ms"] -= frozen["clock"]["cadence_ms"]
            frame["cycle"]["issued_utc_ms"] -= frozen["clock"]["cadence_ms"]
        elif key == "missing_step":
            frame["utc_ms"] += frozen["clock"]["cadence_ms"]
        else:
            frame["cycle"]["issued_utc_ms"] = frame["utc_ms"] + int(key == "issued_after_target")
        alarms[key] = invalid
    return alarms


def run(binary, out, frozen, protocol):
    out.mkdir(mode=0o700)
    for key, document in inputs(frozen, protocol).items():
        (out / (key+".json")).write_bytes(encode(document))
    executable = digest(binary)
    results = {}
    for key in ("observations", "prefix", *frozen["reject"]):
        result = subprocess.run([binary, "replay", out / (key+".json"), out / "thresholds.json"],
                                capture_output=True, timeout=15, check=False)
        (out/(key+".out")).write_bytes(result.stdout)
        (out/(key+".err")).write_bytes(result.stderr)
        results[key] = result.returncode
    require(digest(binary) == executable, "exécutable modifié pendant le rejeu")
    index = {"sha256":{file.name:digest(file) for file in sorted(out.iterdir())},
             "incidents_sha256": WITH_DESERIALIZE, "protocol_sha256":FREEZE, "binary_sha256":executable, "returncodes":results}
    (out/"index.json").write_bytes(encode(index))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=HERE)
    parser.add_argument("--replay", type=Path, help="diagnose_d05, pour générer un dossier neuf")
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    frozen, protocol = freeze(args.repo)
    if args.replay:
        run(args.replay.resolve(), args.folder, frozen, protocol)
    sys.path.insert(0, str(args.repo.resolve()/"scripts/incidents-d05"))
    from check_clock_r14 import verify
    print(json.dumps(verify(args.folder, frozen, protocol), ensure_ascii=False, indent=2, allow_nan=False))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.TimeoutExpired) as exc:
        sys.exit(f"Contrôle R14 impossible, {exc}")
