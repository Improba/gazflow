"""C12 GasLib-135. Run one bounded FIFO sweep or audit an existing journal."""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile
import time

from campaign import RESERVE, budget, memory, partitions, quantile, resources
from cases import digest, encode, require

PER_PROCESS = 1024**3
TIMEOUT_S = 600
CASES = {"full": (), "hourly-grid": ("3600", "0"),
         "half-hourly": ("1800", "1"), "hourly": ("3600", "1")}
PHASES = {"assembly", "factorization", "history", "linear_solve", "newton_total",
          "preparation", "results", "state", "symbolic"}


def schedules(common):
    host = common["host"]
    count = len(host["ids"])
    free = common["free_bytes"]
    require(count in (1, 2, 4) and host["quota"] == count <= budget.allocation(common["host_capacity"])
            and len(set(host["ids"])) == count and all(type(i) is int and i >= 0 for i in host["ids"])
            and 0 < free <= host["memory_limit"] and fingerprint(common["binary"]),
            "Unexpected CPU, memory or build metadata")
    slots = [n for n in (1, 2, 4) if n <= count and RESERVE + n * PER_PROCESS <= free]
    require(slots, "Insufficient memory for GasLib-135")
    return {**{f"{n}x{count // n}": n for n in slots}, "auto": max(slots)}


def config(name, width):
    settings = dict(GAZFLOW_D14_DATASET="GasLib-135", GAZFLOW_D14_STUDY="transient",
                    GAZFLOW_D14_SCENARIO="published", GAZFLOW_D14_ADAPTIVE="1",
                    GAZFLOW_D14_MAX_STEP="300", GAZFLOW_D14_WORKERS=str(width),
                    RAYON_NUM_THREADS=str(width), **dict.fromkeys(budget.NATIVE, "1"))
    if CASES[name]:
        settings["GAZFLOW_D14_OUTPUT_EVERY"], settings["GAZFLOW_D14_ON_DEMAND"] = CASES[name]
    return settings


def fingerprint(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value)


def positive(value):
    return type(value) in (float, int) and 0 < value < math.inf


def identity(job):
    """Keep inputs, all diagnostics, phase call counts and complete sample hash."""
    record = json.loads(job["stdout"])
    require(record.get("outcome") in ("within_budget", "over_budget"),
            f"Unsuccessful D14 run for {job['name']}: {record.get('reason', 'unknown outcome')}")
    duration = record.pop("duration_ms")
    width = len(job["affinity"])
    require(positive(duration) and duration <= (job["end_ns"] - job["start_ns"]) / 1e6
            and all(type(record[k]) is int for k in ("rayon_threads", "worker_budget"))
            and type(job["status"]) is int
            and record.pop("rayon_threads") == record.pop("worker_budget") == width
            and record["budget_ms"] == 2000 and record["study"] == "transient"
            and record["dataset"] == "GasLib-135" and record["scenario"] == "published_flows"
            and (record.pop("outcome"), job["status"]) == (("within_budget", 0)
                if duration < 2000 else ("over_budget", 1)), "Unexpected D14 run or process status")
    detail = record.pop("detail")
    expected = {"simulated_seconds": 86400, "accepted_steps": 288, "rejected_steps": 0,
                "implicit_stages": 1728, "physical_pipes": 141, "cells": 3533,
                "accepted_mode_changes": 0, "factorizations": 2}
    require(all(detail[key] == value for key, value in expected.items()), "Incomplete D14 day")
    stations, inputs = record["station_commands"], record["input_hashes"]
    require(len(stations) == 29 and all(v["command"] == "forced_bypass" for v in stations.values())
            and detail["station_modes_at_end"] == dict.fromkeys(stations, "bypass")
            and record["pressure_boundaries"] == {"source_1": 6e6} and record["mass_boundaries"] == 104
            and set(inputs) == {f"GasLib-135.{ext}" for ext in ("net", "cs", "scn")},
            "Changed stations or boundaries")
    for field in ("linepack_balance_error_kg", "max_local_balance_error_kg_s", "max_local_relative_imbalance"):
        require(type(detail[field]) in (float, int) and math.isfinite(detail[field]), "Nonfinite balance")
    timing = detail["timing"]
    calls = timing.pop("calls_ns")
    require(positive(detail.pop("initializer_ms")) and positive(timing.pop("serialization_ms"))
            and positive(timing["sample_bytes"]) and set(calls) == PHASES
            and all(type(x) is int and x > 0 for n, ns in calls.values() for x in (n, ns))
            and all(map(fingerprint, [*inputs.values(), record["network_hash"], record["conditions_hash"],
                                      detail["terminal_state_hash"], timing["samples_sha256"]])),
            "Incomplete instrumentation or input fingerprints")
    timing["calls"] = {name: pair[0] for name, pair in calls.items()}
    return digest(record), {"result_sha256": digest(detail), "samples_sha256": timing["samples_sha256"],
                            "balance_kg": detail["linepack_balance_error_kg"]}


def verify(row, common, slots, frozen):
    require(row["common"] == common and row["slots"] == slots and "failure" not in row,
            "Incomplete or inconsistent transport pass")
    host = common["host"]
    masks = partitions(host["ids"], slots)
    require(0 < row["sampled_cgroup_peak_bytes"] <= host["memory_limit"] - RESERVE
            and 0 < row["elapsed_ns"] <= TIMEOUT_S * 10**9, "Pass outside its budget")
    jobs = sorted(row["jobs"], key=lambda j: j["start_ns"])
    require([j["name"] for j in jobs] == list(CASES), "Wrong variant list or submission order")
    free_at = [0] * slots
    for i, job in enumerate(jobs):
        slot, name = job["slot"], job["name"]
        require(type(slot) is int and 0 <= slot < slots and (i >= slots or slot == i)
                and job["affinity"] == masks[slot] and job["config"] == config(name, len(masks[slot]))
                and job["observed_affinity"] == sorted(masks[slot]), "Wrong CPU mask or configuration")
        require(free_at[slot] <= job["start_ns"] < job["end_ns"] <= row["elapsed_ns"]
                and all(type(job[key]) is int for key in ("pid", "start_ns", "end_ns", "rss_kib"))
                and positive(job["pid"]) and positive(job["cpu_s"]) and positive(job["rss_kib"]),
                "Overlapping slot or invalid resource data")
        free_at[slot] = job["end_ns"]
        inputs, result = identity(job)
        require(frozen.setdefault("input_sha256", inputs) == inputs
                and frozen.setdefault(name, result) == result, "Input, trajectory or diagnostics changed")


def summarize(rows):
    require(rows, "Empty transport journal")
    common = rows[0]["common"]
    schedule = schedules(common)
    require([row["policy"] for row in rows] == list(schedule), "Missing, duplicate or reordered policy")
    frozen, summary = {}, {}
    for row in rows:
        label = row["policy"]
        slots = schedule[label]
        verify(row, common, slots, frozen)
        jobs = sorted(row["jobs"], key=lambda j: j["start_ns"])
        seconds = row["elapsed_ns"] / 1e9
        summary[label] = dict(slots=slots, threads=len(common["host"]["ids"]) // slots,
                              elapsed_s=seconds, days_per_hour=len(jobs) * 3600 / seconds,
                              cpu_s=sum(job["cpu_s"] for job in jobs),
                              wait_p95_s=quantile([job["start_ns"] / 1e9 for job in jobs]),
                              last_request_s=jobs[-1]["end_ns"] / 1e9,
                              sampled_cgroup_peak_bytes=row["sampled_cgroup_peak_bytes"],
                              under_2s=sum(job["status"] == 0 for job in jobs),
                              processes=[dict(name=j["name"], status=j["status"], cpu_s=j["cpu_s"],
                                              rss_kib=j["rss_kib"], wait_s=j["start_ns"] / 1e9,
                                              elapsed_s=(j["end_ns"] - j["start_ns"]) / 1e9,
                                              duration_ms=json.loads(j["stdout"])["duration_ms"])
                                         for j in jobs])
    return dict(common=common, identities=frozen, policies=summary)


def launch(binary, name, mask):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
    env.update(config(name, len(mask)))
    output, errors = tempfile.TemporaryFile(), tempfile.TemporaryFile()

    def pin():
        os.sched_setaffinity(0, mask)
        require(os.sched_getaffinity(0) == set(mask), "Child affinity truncated")

    try:
        # Single-threaded supervisor. Rayon inherits this mask on exec.
        proc = subprocess.Popen([binary, "--bench"], stdout=output, stderr=errors,
                                env=env, preexec_fn=pin)
    except BaseException:
        output.close()
        errors.close()
        raise
    return proc, output, errors


def collect(active, row, slot, begin, block):
    proc, output, errors, job = active[slot]
    pid, status, usage = os.wait4(proc.pid, 0 if block else os.WNOHANG)
    if not pid:
        return None
    proc.returncode = os.waitstatus_to_exitcode(status)
    del active[slot]
    job.update(end_ns=time.monotonic_ns() - begin, status=proc.returncode,
               cpu_s=usage.ru_utime + usage.ru_stime, rss_kib=usage.ru_maxrss)
    for field, stream in (("stdout", output), ("stderr", errors)):
        with stream:
            stream.seek(0)
            job[field] = stream.read().decode(errors="replace")
    row["jobs"].append(job)
    return job


def execute(binary, row, cancelled):
    host, slots = row["common"]["host"], row["slots"]
    masks = partitions(host["ids"], slots)
    pending, active = list(CASES), {}
    row.update(jobs=[], sampled_cgroup_peak_bytes=memory(), started_unix_ns=time.time_ns())
    begin = time.monotonic_ns()
    try:
        require(host["memory_limit"] - row["sampled_cgroup_peak_bytes"] >= RESERVE + slots * PER_PROCESS,
                "Insufficient memory for requested concurrency")
        while pending or active:
            require(not cancelled, "Transport campaign interrupted")
            require(resources() == host, "Effective limits changed")
            row["sampled_cgroup_peak_bytes"] = max(row["sampled_cgroup_peak_bytes"], memory())
            require(row["sampled_cgroup_peak_bytes"] + RESERVE <= host["memory_limit"],
                    "Memory reserve breached")
            require(time.monotonic_ns() - begin < TIMEOUT_S * 10**9, "Transport timeout")
            for slot, mask in enumerate(masks):
                if slot not in active and pending:
                    require(not cancelled, "Transport campaign interrupted")
                    name = pending.pop(0)
                    job = dict(name=name, slot=slot, affinity=mask, config=config(name, len(mask)),
                               start_ns=time.monotonic_ns() - begin)
                    proc, output, errors = launch(binary, name, mask)
                    active[slot] = proc, output, errors, job
                    job.update(pid=proc.pid, observed_affinity=sorted(os.sched_getaffinity(proc.pid)))
                    require(job["observed_affinity"] == sorted(mask), "Unpinned simulation")
            for slot in list(active):
                job = collect(active, row, slot, begin, False)
                if job is not None:
                    require(job["status"] in (0, 1) and job["stdout"], "D14 exited without data")
                    identity(job)
            if active:
                time.sleep(.025)
    finally:
        for proc, *_ in active.values():
            try:
                os.kill(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        for slot in list(active):
            collect(active, row, slot, begin, True)
        row["elapsed_ns"] = time.monotonic_ns() - begin


def measure(binary, journal, cancelled):
    host = resources()
    common = dict(host=host, host_capacity=float(os.environ["GAZFLOW_CPU_HOST_CAPACITY"]),
                  binary=sha256(binary.read_bytes()).hexdigest(), free_bytes=host["memory_limit"] - memory())
    schedule = schedules(common)
    rows, frozen = [], {}
    with journal.open("x") as stream:
        for policy, slots in schedule.items():
            row = dict(common=common, policy=policy, slots=slots)
            try:
                for before in (True, False):
                    require(not cancelled and resources() == host
                            and sha256(binary.read_bytes()).hexdigest() == common["binary"],
                            "Interrupted campaign or changed resources")
                    if before:
                        execute(binary, row, cancelled)
                verify(row, common, slots, frozen)
            except BaseException as exc:
                row["failure"] = str(exc) or type(exc).__name__
                raise
            finally:
                stream.write(encode(row).decode() + "\n")
                stream.flush()
            rows.append(row)
    return summarize(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", type=Path)
    parser.add_argument("--binary", type=Path, help="Omit to verify an existing journal")
    args = parser.parse_args()
    if args.binary:
        cancelled = []
        for sig in (signal.SIGINT, signal.SIGTERM):
            signal.signal(sig, lambda signum, frame: cancelled.append(signum))
        report = measure(args.binary.resolve(strict=True), args.journal, cancelled)
    else:
        report = summarize([json.loads(line) for line in args.journal.read_text().splitlines()])
    print(json.dumps(report, indent=2, allow_nan=False))
