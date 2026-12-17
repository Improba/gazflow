"""One serial C12 campaign, alternating measured full/resumed pairs after negative controls."""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
import signal
import statistics
import subprocess
import tempfile
import time

from campaign import PER_CASE, RESERVE, budget, checked_count, memory, quantile, resources
from cases import VARIANTS, audit, case, digest, encode, require

TIMEOUT_S = 20
INVALID = {
    "threshold": ("limits", "scheduled_mass_difference_kg"),
    "solver": ("template", "solver_options", "relative_tolerance"),
    "history": ("template", "initial", "pipe_profiles", "trunk", 1, "pressure_pa_abs"),
    "network": ("network", "edges", 0, "roughness_m"),
    "locked": ("dispatch", "periods", 0, "offers", 0, "eur_per_kg"),
}


def inputs(test):
    cases = [case(name) for name in VARIANTS]
    if test in INVALID:
        path = INVALID[test]
        target = cases[1]
        for key in path[:-1]:
            target = target[key]
        target[path[-1]] = target.get(path[-1], 1e-8) * 1.001
    if test == "adaptive":
        cases[0]["template"]["solver_options"]["step_control"]["adaptive"] = True
    return cases


def order(rounds):
    require(type(rounds) is int and 1 <= rounds <= 20, "Expected 1 to 20 pairs")
    yield "ordinary", "ordinary"
    for test in [*INVALID, "adaptive"]:
        yield test, "reuse"
    for cycle in range(-1, rounds):
        for mode in (["reuse", "full"] if cycle % 2 else ["full", "reuse"]):
            yield str(cycle), mode


def execute(binary, host, test, mode):
    cpu = None if host.get("mode") == "functional" else host["ids"][0]
    env = dict(os.environ, RAYON_NUM_THREADS="1", **dict.fromkeys(budget.NATIVE, "1"))
    raw = encode(inputs(test))
    peak = memory()
    require(peak + RESERVE + PER_CASE <= host["memory_limit"], "Memory reserve unavailable")
    with tempfile.TemporaryFile() as source, tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        source.write(raw)
        source.seek(0)
        start = time.monotonic_ns()
        child = subprocess.Popen([binary, mode], stdin=source, stdout=out, stderr=err, env=env,
                                 preexec_fn=None if cpu is None else lambda: os.sched_setaffinity(0, [cpu]))
        failure = None
        try:
            while True:
                peak = max(peak, memory())
                if peak + RESERVE > host["memory_limit"]:
                    failure = "memory"
                if time.monotonic_ns() - start > TIMEOUT_S * 10**9:
                    failure = "timeout"
                if failure:
                    # The child has not been reaped. Leave wait4 in charge of all accounting.
                    try:
                        os.kill(child.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                pid, code, usage = os.wait4(child.pid, 0 if failure else os.WNOHANG)
                if pid:
                    child.returncode = os.waitstatus_to_exitcode(code)
                    break
                time.sleep(.002)
        finally:
            if child.returncode is None:
                child.kill()
                child.wait()
        elapsed = time.monotonic_ns() - start
        out.seek(0)
        err.seek(0)
        data = out.read()
        return {"test": test, "mode": mode, "cpu": cpu, "input_sha256": sha256(raw).hexdigest(),
                "failure": failure, "exit": child.returncode, "error": err.read().decode(errors="replace")[:2000],
                "wall_ns": elapsed, "cpu_s": usage.ru_utime + usage.ru_stime, "rss_kib": usage.ru_maxrss,
                "peak_bytes": peak, "report": json.loads(data) if child.returncode == 0 else None}


def valid_hash(value):
    return isinstance(value, str) and re.fullmatch("[a-f0-9]{64}", value)


def verify_evidence(row):
    """Only accepted histories. Return the common material independent of avoided stages."""
    identities, snapshots, traces = [], [], []
    total, reused, largest = 0, 0, 0
    families = row["report"]["evidence"]
    require(len(families) == 2, "Strict thresholds require a separate family")
    for group, count in zip(families, (14, 2)):
        require(len(group["traces"]) == len(group["work"]) == count, "Missing replay")
        key = None
        for index, (trace, work) in enumerate(zip(group["traces"], group["work"])):
            times = trace["accepted_times_s"]
            require(len(times) == work["accepted_steps"] == 19 and times[:6] == [10, 20, 30, 40, 50, 60]
                    and times[-1] == 180 and all(a < b for a, b in zip(times, times[1:])),
                    "Prefix contains a retry, overlap or gap")
            require(all(valid_hash(trace[k]) for k in ("samples_sha256", "prefix_samples_sha256",
                    "prefix_balance_sha256", "final_balance_sha256")), "Missing state or balance proof")
            skip = 6 if row["mode"] == "reuse" and index else 0
            require(work["reused_steps"] == skip and type(work["solved_stages"]) is int
                    and work["solved_stages"] >= len(times) - skip
                    and type(work["rejected_steps"]) is int and work["rejected_steps"] >= 0
                    and type(work["history_json_bytes"]) is int and work["history_json_bytes"] > 0,
                    "Invalid physical work counts")
            current = (work["inputs_sha256"], work["checkpoint_sha256"], work["history_json_bytes"])
            require(valid_hash(current[0]) and valid_hash(current[1]) and (key is None or key == current),
                    "Inconsistent parameters, controller or saved state")
            key = current
            snapshots.append((trace["prefix_samples_sha256"], trace["prefix_balance_sha256"]))
            traces.append((trace, work["solved_stages"] + 2 * skip, work["rejected_steps"]))
            total += work["solved_stages"]
            reused += skip
            largest = max(largest, work["history_json_bytes"])
        identities.append(key)
    require(identities[0][0] != identities[1][0] and identities[0][1] != identities[1][1]
            and len(set(snapshots)) == 1, "Unverified strict separation or frozen past")
    return {"proof": digest((identities, traces)), "families": identities, "prefix": snapshots[0],
            "reused": reused, "solved": total, "history_json_bytes": largest}


def verify_exit(row):
    require(row["failure"] is None, f"Aborted process: {row['failure']}")
    if row["test"] in INVALID or row["test"] == "adaptive":
        wanted = ("not an eligible C12 fixed hydraulic run" if row["test"] == "adaptive"
                  else "révision du préfixe ou paramètres C12 différents")
        require(row["exit"] == 1 and row["report"] is None and wanted in row["error"],
                f"Negative control failed: {row['test']} {row['error']}")
        return False
    require(row["exit"] == 0, f"Process failed: {row['error']}")
    return True


def summarize(rows, functional=False):
    require(rows, "Empty C12 prefix log")
    config = rows[0]["config"]
    schedule = list(order(config["rounds"]))
    host = config["host"]
    checked_count(host, config["host_capacity"], functional)
    cpu = None if functional else host["ids"][0]
    require(len(set(host["ids"])) == len(host["ids"]) and valid_hash(config["binary"])
            and len(rows) == len(schedule), "Incomplete or unbounded experiment")
    ordinary, proof, accounts, totals = None, None, {}, {}
    for row, (test, mode) in zip(rows, schedule):
        require(row["config"] == config and (row["test"], row["mode"]) == (test, mode)
                and row["input_sha256"] == digest(inputs(test)) and row["cpu"] == cpu
                and 0 < row["cpu_s"] < math.inf and row["rss_kib"] > 0
                and 0 < row["peak_bytes"] <= host["memory_limit"] - RESERVE
                and 0 < row["wall_ns"] <= TIMEOUT_S * 10**9, "Unexpected input, schedule or resources")
        if not verify_exit(row):
            continue
        data = row["report"]
        require(data["input_sha256"] == row["input_sha256"] and data["mode"] == mode
                and 0 < data["elapsed_ns"] <= row["wall_ns"] and len(data["results"]) == 8,
                "Wrong binary response")
        results = data["results"]
        if mode == "ordinary":
            ordinary = digest(results)
            accounts = {name: audit(name, result) for name, result in zip(VARIANTS, results)}
            require(len({account["prefix_sha256"] for account in accounts.values()}) == 1,
                    "Different C11 physical histories")
            continue
        require(digest(results) == ordinary, "Changed result, rejection, stock or price")
        control = verify_evidence(row)
        proof = proof or control["proof"]
        require(control["proof"] == proof and totals.setdefault(mode, control) == control,
                "Divergent accepted samples, extrema, diagnostics or number of stages")
    require(totals["full"]["solved"] - totals["reuse"]["solved"] == 168, "Unexpected stage difference")
    if functional:
        return {"mode": "functional", "config": config, "negative_controls": len(INVALID) + 1,
                "arms": totals, "results_sha256": ordinary, "accounts": accounts}
    metrics = {}
    for mode in ("full", "reuse"):
        selected = [r for r in rows if r["mode"] == mode and r["test"].isdigit()]
        times = [r["report"]["elapsed_ns"] / 1e6 for r in selected]
        metrics[mode] = {"median_ms": statistics.median(times), "p95_ms": quantile(times),
                         "max_ms": max(times), "wall_median_ms": statistics.median(r["wall_ns"] for r in selected) / 1e6,
                         "median_cpu_ms": statistics.median(r["cpu_s"] for r in selected) * 1000,
                         "max_rss_kib": max(r["rss_kib"] for r in selected), **totals[mode]}
    return {"config": config, "negative_controls": len(INVALID) + 1, "arms": metrics,
            "results_sha256": ordinary, "accounts": accounts}


def main():
    def interrupt(_number, _frame):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, interrupt)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", type=Path)
    parser.add_argument("--functional", action="store_true", help="Check serially under quota 1 without CPU pinning")
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--rounds", default=2, type=int)
    args = parser.parse_args()
    if args.binary:
        binary = args.binary.resolve(strict=True)
        config = {"binary": sha256(binary.read_bytes()).hexdigest(), "rounds": args.rounds,
                  "host": resources(args.functional), "host_capacity": float(os.environ["GAZFLOW_CPU_HOST_CAPACITY"])}
        with args.journal.open("x") as output:
            for test, mode in order(args.rounds):
                require(config["binary"] == sha256(binary.read_bytes()).hexdigest(), "Binary changed")
                if args.functional:
                    require(resources(True) == config["host"], "Cgroup limits changed")
                row = {"config": config, **execute(binary, config["host"], test, mode)}
                if args.functional:
                    require(resources(True) == config["host"], "Cgroup limits changed")
                print(encode(row).decode(), file=output, flush=True)
                verify_exit(row)
    result = summarize([json.loads(line) for line in args.journal.read_text().splitlines()], args.functional)
    print(json.dumps(result, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
