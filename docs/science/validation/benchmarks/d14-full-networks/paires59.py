"""Comparer Auto à Reference sur GasLib-135, sans sondes de phase, sous Linux."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from newton57 import DAY, ESTIMATORS, FIELDS, digest, number, require
from paires57 import ENV, metrics

ARMS = ("reference", "auto")
DEFAULT_ARMS = ("reference", "default")
LAWS = ("thermal_relaxation", "isothermal")
SETTINGS = {k: v for k, v in ENV.items() if k != "GAZFLOW_D14_PIPE_STORAGE"}
SETTINGS["GAZFLOW_D14_PROOF"] = "1"


def schedule(pairs, arms=ARMS):
    require(pairs > 0, "Au moins une paire mesurée")
    for law in LAWS:
        for estimator in ESTIMATORS:
            for pair in range(pairs + 1):
                for arm in arms if pair % 2 == 0 else reversed(arms):
                    yield law, estimator, pair, arm


def measure(binary, key, *, workers=2):
    law, estimator, _, arm = key
    env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
    env.update(SETTINGS, GAZFLOW_D14_PIPE_STORAGE=law, GAZFLOW_D14_ESTIMATOR=estimator)
    env.update(GAZFLOW_D14_WORKERS=str(workers), RAYON_NUM_THREADS=str(workers))
    if arm != "default":
        env["GAZFLOW_D14_NEWTON"] = arm
    binary_hash = sha256(binary.read_bytes()).hexdigest()
    with tempfile.TemporaryFile() as output:
        start = time.monotonic()
        with subprocess.Popen([str(binary.resolve()), "--bench"], stdout=output, env=env) as proc:
            _, status, usage = os.wait4(proc.pid, 0)
            proc.returncode = os.waitstatus_to_exitcode(status)
            elapsed = time.monotonic() - start
        output.seek(0)
        record = json.load(output)
    return dict(key=key, binary_sha256=binary_hash, record=record, returncode=proc.returncode,
                elapsed_s=elapsed, cpu_s=usage.ru_utime + usage.ru_stime, peak_rss_kib=usage.ru_maxrss)


def inspect_run(row, key, *, check_default=False, workers=2):
    law, estimator, _, arm = key
    require(tuple(row["key"]) == key, f"{key} ordre des paires incohérent")
    inputs = row["record"].copy()
    detail = inputs.pop("detail").copy()
    duration = inputs.pop("duration_ms")
    budget = inputs["budget_ms"]
    outcome = inputs.pop("outcome")
    cost = {k: row[k] for k in ("elapsed_s", "cpu_s", "peak_rss_kib")}
    cost["duration_ms"] = duration
    require(all(number(x) and x > 0 for x in cost.values()) and duration <= 1000 * cost["elapsed_s"]
            and budget == 2000 and (row["returncode"], outcome) == (
                (0, "within_budget") if duration < budget else (1, "over_budget")),
            f"{key} temps ou statut incohérent")
    stations = inputs["station_commands"]
    require(inputs["dataset"] == "GasLib-135" and inputs["study"] == "transient"
            and inputs["scenario"] == "published_flows" and inputs["nomination"] == "nomination_1"
            and inputs["worker_budget"] == inputs["rayon_threads"] == workers
            and inputs["pressure_boundaries"] == {"source_1": 6e6} and inputs["mass_boundaries"] == 104
            and len(stations) == 29 and all(v["command"] == "forced_bypass" for v in stations.values())
            and detail["station_modes_at_end"] == dict.fromkeys(stations, "bypass")
            and detail["accepted_mode_changes"] == 0 and detail["simulated_seconds"] == DAY
            and detail["cells"] == 3533 and detail["physical_pipes"] == 141,
            f"{key} cas ou durée modifiés")
    proof = detail["proof"].copy()
    detail["proof"] = proof
    # Older explicit-policy logs predate the default marker.
    inherited = proof.pop("newton_default", None if check_default else False)
    expected = "auto" if arm == "default" else arm
    require(inherited is (arm == "default") and "timing" not in detail
            and detail.pop("requested_newton_policy") == expected
            and proof["pipe_storage"] == law and proof["estimator"] == estimator
            and proof["adaptive"] is True and proof["max_seconds"] == 300,
            f"{key} politique, instrumentation ou paramètres incorrects")
    require(detail["accepted_steps"] == 288 and detail["rejected_steps"] == 0
            and detail["implicit_stages"] == (1728 if estimator == "step_doubling" else 580)
            and detail["factorizations"] > 0 and all(number(detail[k]) for k in FIELDS[:-1]),
            f"{key} étapes ou bilans incohérents")
    require(set(inputs["input_hashes"]) == {f"GasLib-135.{ext}" for ext in ("net", "cs", "scn")}
            and all(map(digest, (*inputs["input_hashes"].values(), inputs["conditions_hash"],
                                 inputs["network_hash"], proof["series_sha256"],
                                 detail["terminal_state_hash"], row["binary_sha256"]))),
            f"{key} empreinte absente")
    detail.pop("initializer_ms")
    return (inputs, row["binary_sha256"]), detail, cost


def analyze(rows, pairs, arms=ARMS):
    contract, groups, samples = None, {}, {}
    policies = {}
    for key, row in zip(schedule(pairs, arms), rows, strict=True):
        law, estimator, pair, arm = key
        inputs, identity, cost = inspect_run(row, key, check_default=arms == DEFAULT_ARMS)
        if arms == DEFAULT_ARMS:
            detail = row["record"]["detail"]
            policies[arm] = dict(newton_default=detail["proof"]["newton_default"],
                                 requested_newton_policy=detail["requested_newton_policy"])
        if contract is None:
            contract = inputs
        require(contract == inputs, f"{key} changement de binaire ou de données")
        group = groups.setdefault(f"{law}/{estimator}", {})
        require(group.setdefault("identity", identity) == identity, f"{key} séries ou bilans différents")
        if pair:
            samples.setdefault((law, estimator, arm), []).append(cost)
    for (law, estimator, arm), values in samples.items():
        group = groups[f"{law}/{estimator}"]
        group[arm] = {k: metrics([r[k] for r in values]) for k in values[0]}
    for group in groups.values():
        for field in ("duration_ms", "cpu_s"):
            a, b = [group[arm][field]["values"] for arm in arms]
            group[field + "_paired_change_percent"] = metrics(
                [100 * (y / x - 1) for x, y in zip(a, b, strict=True)])
    inputs, binary = contract
    report = dict(performance_qualified=False, binary_sha256=binary, settings=SETTINGS,
                  inputs={k: inputs[k] for k in ("input_hashes", "network_hash", "conditions_hash")},
                  pairs=pairs, warmup_pairs=1, first_measured_order=arms[::-1], comparisons=groups)
    if policies:
        report["policies"] = policies
    return report


def launch(binary, log, pairs, arms):
    for key in schedule(pairs, arms):
        row = measure(binary, key)
        log.write(json.dumps(row, allow_nan=False) + "\n")
        log.flush()
        print(*key, row["record"].get("duration_ms"), "ms", flush=True)
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, nargs="?")
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pairs", type=int, default=20)
    parser.add_argument("--default", action="store_true",
                        help="Laisser le constructeur choisir la politique du deuxième bras")
    args = parser.parse_args()
    arms = DEFAULT_ARMS if args.default else ARMS
    name = "paires60" if args.default else "paires59"
    journal = args.folder / f"{name}.jsonl"
    if args.binary:
        args.folder.mkdir(parents=True, exist_ok=True)
        with journal.open("x") as log:
            report = analyze(launch(args.binary, log, args.pairs, arms), args.pairs, arms)
    else:
        report = analyze(map(json.loads, journal.read_text().splitlines()), args.pairs, arms)
    (args.folder / f"{name}.json").write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
