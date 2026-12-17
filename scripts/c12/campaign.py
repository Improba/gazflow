"""Bounded C12 process scheduler. A scenario runs the two serial C11 replay strategies."""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

from cases import VARIANTS, audit, case, digest, encode, require

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "cpu"))
import budget

# Admission estimates, not measured requirements. Leave room for controller and transient data.
RESERVE = 256 * 1024**2
PER_CASE = 128 * 1024**2


def policies(count, free):
    require(count in (1, 2, 4), "Expected one, two or four CPUs")
    slots = [n for n in (1, 2, 4) if n <= count and RESERVE + n * PER_CASE <= free]
    require(slots, "Insufficient memory for one plan")
    # The study service assembles sequentially. Give priority to independent scenarios.
    return {**{f"{n}x{count // n}": n for n in slots}, "auto": max(slots)}


def checked_count(host, capacity, functional):
    ids = host["ids"]
    if functional:
        require(host.get("mode") == "functional" and ids and len(ids) == len(set(ids))
                and all(type(cpu) is int and cpu >= 0 for cpu in ids)
                and host["quota"] == 1 and budget.allocation(capacity) >= 1
                and type(host["memory_limit"]) is int and host["memory_limit"] >= RESERVE + PER_CASE,
                "Functional checks require a one-CPU quota and bounded memory")
        return 1
    require("mode" not in host and len(ids) in (1, 2, 4) and host["quota"] == len(ids)
            and len(ids) <= budget.allocation(capacity),
            "A hard, pre-reserved quota and matching affinity are required")
    return len(ids)


def resources(functional=False):
    ids, quotas = budget.observe()
    require(quotas, "Explicit CPU quota required")
    if functional and ("GAZFLOW_CPU_SHARE" in os.environ or "GAZFLOW_CPU_QUOTA" in os.environ):
        budget.verify(ids, quotas, os.environ)
    host = {"ids": ids, "quota": min(quotas)}
    if functional:
        host["mode"] = "functional"
    else:
        checked_count(host, float(os.environ["GAZFLOW_CPU_HOST_CAPACITY"]), False)
    # This bench runs in a private Docker cgroup with its own memory ceiling.
    require("0::/" in Path("/proc/self/cgroup").read_text().splitlines(),
            "Use a private cgroup v2 namespace")
    host["memory_limit"] = int(Path("/sys/fs/cgroup/memory.max").read_text())
    if functional:
        checked_count(host, float(os.environ["GAZFLOW_CPU_HOST_CAPACITY"]), True)
    return host


def memory():
    return int(Path("/sys/fs/cgroup/memory.current").read_text())


def partitions(ids, slots):
    require(slots in (1, 2, 4) and len(ids) % slots == 0 and len(set(ids)) == len(ids),
            "Incompatible CPU allocation")
    size = len(ids) // slots
    return [ids[i:i+size] for i in range(0, len(ids), size)]


def slot_masks(host, slots):
    if host.get("mode") == "functional":
        require(slots == 1, "Functional checks must run serially")
        return [None]  # No requested mask. The child inherits the entire affinity.
    return partitions(host["ids"], slots)


def width(mask):
    return 1 if mask is None else len(mask)


def launch(binary, name, ids):
    env = dict(os.environ, RAYON_NUM_THREADS=str(width(ids)), **dict.fromkeys(budget.NATIVE, "1"))
    output = tempfile.TemporaryFile()
    try:
        with tempfile.TemporaryFile() as data:
            data.write(encode(case(name)))
            data.seek(0)
            # Single-threaded supervisor, before exec. The parent keeps the container mask.
            child = subprocess.Popen([binary], stdin=data, stdout=output, env=env,
                                     preexec_fn=None if ids is None else lambda: os.sched_setaffinity(0, ids))
        return child, output
    except BaseException:
        output.close()
        raise


def stop(active):
    for proc, *_ in active.values():
        if proc.poll() is None:
            proc.kill()
    for proc, output, *_ in active.values():
        proc.wait()
        output.close()


def execute(binary, host, slots):
    masks = slot_masks(host, slots)
    pending = list(VARIANTS)
    active, completed = {}, []
    peak = memory()
    require(host["memory_limit"] - peak >= RESERVE + slots * PER_CASE, "Insufficient memory")
    begin = time.monotonic_ns()
    try:
        while pending or active:
            for slot, ids in enumerate(masks):
                if slot not in active and pending:
                    name = pending.pop(0)
                    started = time.monotonic_ns() - begin
                    child, output = launch(binary, name, ids)
                    active[slot] = child, output, name, started
            peak = max(peak, memory())
            require(peak + RESERVE <= host["memory_limit"], "Memory reserve breached")
            require(time.monotonic_ns() - begin < 600 * 10**9, "Campaign timed out")
            for slot, (child, output, name, started) in list(active.items()):
                pid, status, usage = os.wait4(child.pid, os.WNOHANG)
                if not pid:
                    continue
                child.returncode = os.waitstatus_to_exitcode(status)
                ended = time.monotonic_ns() - begin
                require(child.returncode == 0, f"{name} exited with {child.returncode}")
                output.seek(0)
                data = json.load(output)
                output.close()
                del active[slot]
                require(data["input_sha256"] == digest(case(name)) and data["cpus"] == width(masks[slot]),
                        "Unexpected input or CPU count")
                completed.append({"name": name, "slot": slot, "affinity": masks[slot],
                                  "start_ns": started, "end_ns": ended,
                                  "cpu_s": usage.ru_utime + usage.ru_stime, "rss_kib": usage.ru_maxrss,
                                  **data})
            if len(active) == slots or (active and not pending):
                time.sleep(.001)
        return {"elapsed_ns": time.monotonic_ns() - begin, "jobs": completed,
                "sampled_cgroup_peak_bytes": peak}
    finally:
        stop(active)


def quantile(values):
    return sorted(values)[math.ceil(.95 * len(values)) - 1]


def verify_pass(row, accounts):
    masks = slot_masks(row["host"], row["slots"])
    jobs = sorted(row["jobs"], key=lambda job: job["start_ns"])
    require([job["name"] for job in jobs] == list(VARIANTS), "Changed FIFO order or case list")
    require(0 < row["sampled_cgroup_peak_bytes"] <= row["host"]["memory_limit"] - RESERVE,
            "Memory budget exceeded")
    free_at = [0] * len(masks)
    for job in jobs:
        name, slot = job["name"], job["slot"]
        require(0 <= slot < len(masks) and job["affinity"] == masks[slot]
                and job["cpus"] == width(masks[slot]), "Wrong affinity")
        require(free_at[slot] <= job["start_ns"] < job["end_ns"] <= row["elapsed_ns"]
                and 0 < job["cpu_s"] < math.inf and job["rss_kib"] > 0,
                "Overlapping slot or invalid measurements")
        free_at[slot] = job["end_ns"]
        account = audit(name, job["result"])
        require(account["input_sha256"] == job["input_sha256"]
                and accounts.setdefault(name, account) == account, "Replay or input changed")
    require(len({x["prefix_sha256"] for x in accounts.values()}) == 1, "Changed common prefix")


def summarize(rows, functional=False):
    require(rows, "Empty C12 journal")
    first = rows[0]
    host = first["host"]
    count = checked_count(host, first["host_capacity"], functional)
    if functional:
        require(first["free_bytes"] <= host["memory_limit"], "Invalid free memory")
    schedule = policies(count, first["free_bytes"])
    require(first["rounds"] > 0 and len(rows) == first["rounds"] * len(schedule), "Incomplete rounds")
    accounts, summary = {}, {}
    sequence = list(schedule)
    for index, row in enumerate(rows):
        cycle, offset = divmod(index, len(sequence))
        policy = sequence[(cycle + offset) % len(sequence)]
        require(all(row[k] == first[k] for k in ("host", "host_capacity", "binary", "free_bytes", "rounds"))
                and row["policy"] == policy and row["slots"] == schedule[policy] and row["round"] == cycle,
                "Changed campaign, build or scheduling policy")
        verify_pass(row, accounts)
    if functional:
        return {"mode": "functional", "accounts": accounts, "host": dict(sorted(host.items())),
                "binary": first["binary"],
                "rounds": first["rounds"], "passes": len(rows)}
    for policy, slots in schedule.items():
        subset = [row for row in rows if row["policy"] == policy]
        jobs = [job for row in subset for job in row["jobs"]]
        elapsed = sum(row["elapsed_ns"] for row in subset) / 1e9
        summary[policy] = {
            "slots": slots, "cpus_per_scenario": count // slots, "scenarios": len(jobs),
            "completed_per_hour": len(jobs) * 3600 / elapsed,
            "comparable_pairs_per_hour": sum(accounts[j["name"]]["savings_eur"] is not None
                                             for j in jobs) * 3600 / elapsed,
            "elapsed_s": elapsed, "cpu_s": sum(j["cpu_s"] for j in jobs),
            "wait_p95_s": quantile([j["start_ns"] / 1e9 for j in jobs]),
            "interactive_p95_s": quantile([j["end_ns"] / 1e9 for j in jobs
                                           if j["name"].startswith("interactive")]),
            "sampled_cgroup_peak_bytes": max(r["sampled_cgroup_peak_bytes"] for r in subset),
        }
    return {"accounts": accounts, "policies": summary, "host": host, "binary": first["binary"]}


def measure(binary, log, rounds, functional=False):
    require(rounds >= 1, "At least one round required")
    host = resources(functional)
    common = {"host": host, "host_capacity": float(os.environ["GAZFLOW_CPU_HOST_CAPACITY"]),
              "rounds": rounds, "binary": sha256(binary.read_bytes()).hexdigest(),
              "free_bytes": host["memory_limit"] - memory()}
    schedule = policies(checked_count(host, common["host_capacity"], functional), common["free_bytes"])
    order = list(schedule)
    rows, accounts = [], {}
    with log.open("x") as stream:
        for cycle in range(rounds):
            for policy in order:
                for before in (True, False):
                    require(resources(functional) == host and sha256(binary.read_bytes()).hexdigest() == common["binary"],
                            "Host or executable changed")
                    if before:
                        trial = execute(binary, host, schedule[policy])
                row = dict(common, round=cycle, policy=policy, slots=schedule[policy], **trial)
                stream.write(encode(row).decode() + "\n")
                stream.flush()
                verify_pass(row, accounts)
                rows.append(row)
            order = order[1:] + order[:1]
    return summarize(rows, functional)


def interrupt(signum, frame):
    raise KeyboardInterrupt


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, interrupt)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", type=Path)
    parser.add_argument("--functional", action="store_true", help="Check serially under quota 1 without CPU pinning")
    parser.add_argument("--binary", type=Path, help="Omit to verify and summarize an existing journal")
    parser.add_argument("--rounds", type=int, default=1)
    args = parser.parse_args()
    if args.binary:
        result = measure(args.binary.resolve(strict=True), args.journal, args.rounds, args.functional)
    else:
        result = summarize([json.loads(line) for line in args.journal.read_text().splitlines()], args.functional)
    print(json.dumps(result, indent=2, allow_nan=False))
