"""Interleaved GasLib-135 measurements with a bounded Linux cgroup v2."""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "scripts" / "cpu"))
import budget

LEVELS = (1, 2, 4)
SHARED_KEYS = (*budget.NATIVE, "GAZFLOW_CPU_HOST_CAPACITY", "GAZFLOW_CPU_SHARE", "GAZFLOW_CPU_QUOTA",
               "GAZFLOW_MAX_CONCURRENT_SIMULATIONS", "CARGO_BUILD_JOBS", "RUST_TEST_THREADS",
               "RAYON_NUM_THREADS")
PHASES = ("assembly", "factorization", "history", "linear_solve", "newton_total",
          "preparation", "results", "state", "symbolic")
SETTINGS = {"GAZFLOW_D14_DATASET": "GasLib-135", "GAZFLOW_D14_STUDY": "transient",
            "GAZFLOW_D14_SCENARIO": "published", "GAZFLOW_D14_ADAPTIVE": "1",
            "GAZFLOW_D14_MAX_STEP": "300", "OMP_NUM_THREADS": "1",
            "MKL_NUM_THREADS": "1", "OPENBLAS_NUM_THREADS": "1"}


def require(test, reason):
    if not test:
        raise ValueError(reason)


def positive(value):
    return type(value) in (float, int) and 0 < value < math.inf


def digest(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value)


def resources():
    """Observe affinity, package/core IDs and all visible CPU quotas (host or container)."""
    root = Path("/sys/fs/cgroup")
    require((root / "cgroup.controllers").exists(), "cgroup v2 required")
    relative = next(line[3:] for line in Path("/proc/self/cgroup").read_text().splitlines()
                    if line.startswith("0::"))
    group = root / relative.lstrip("/")
    require(".." not in group.parts and group.is_dir(), "Cannot locate CPU cgroup")
    quotas = []
    while True:
        limit = group / "cpu.max"
        if limit.exists():
            quota, period = limit.read_text().split()
            if quota != "max":
                quotas.append(int(quota) / int(period))
        if group == root:
            break
        group = group.parent
    cores = []
    for cpu in sorted(os.sched_getaffinity(0)):
        topology = Path(f"/sys/devices/system/cpu/cpu{cpu}/topology")
        cores.append([cpu, int((topology / "physical_package_id").read_text()),
                      int((topology / "core_id").read_text())])
    model = next(line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                 if line.startswith(("model name", "Hardware")))
    return {"cpu": model, "cores": cores, "quotas": quotas}


def allowance(host):
    cores, quotas = host["cores"], host["quotas"]
    require(cores and len({c[0] for c in cores}) == len(cores)
            and all(positive(q) for q in quotas), "Invalid host capacity")
    capacity = min([len(cores), *quotas])
    return min(4, int(capacity / 2)) if capacity >= 2 else capacity / 2


def proposed_limits(host):
    """Choose one logical processor per package/core, preserving the host reserve."""
    ids = {}
    for cpu, package, core in host["cores"]:
        ids.setdefault((package, core), cpu)
    quota = min(allowance(host), len(ids))
    require(quota >= .01, "Host quota below Docker minimum")
    selected = list(ids.values())[:max(1, int(quota))]
    return {"cpuset": ",".join(map(str, selected)), "cpus": math.floor(100000 * quota) / 100000}


def workers(host, container):
    cap = allowance(host)
    cores, quotas = container["cores"], container["quotas"]
    require(host["cpu"] == container["cpu"] and cores and all(c in host["cores"] for c in cores)
            and len({tuple(c[1:]) for c in cores}) == len(cores),
            "Pin distinct physical cores from the measured host")
    require(quotas and all(positive(q) for q in quotas) and min(quotas) <= cap
            and len(cores) <= max(1, cap), "Missing or excessive CPU quota or affinity")
    return min(len(cores), max(1, int(min(quotas))))


def campaign_workers(campaign):
    """Keep the original pinned contract for old logs. Shared timing is exploratory only."""
    host, container = campaign["host"], campaign["container"]
    if "mode" not in host:
        require("shared_environment" not in campaign, "Unmarked shared allocation")
        return workers(host, container)
    require(host["mode"] == "shared" and campaign["dedicated"] is False,
            "Shared timing is not eligible for qualification")
    env = campaign.get("shared_environment")
    require(isinstance(env, dict) and set(env) == set(SHARED_KEYS)
            and all(isinstance(v, str) for v in env.values()), "Missing shared budget")
    allowance(host)  # Validate the host snapshot before comparing capacity.
    cores, quotas = container["cores"], container["quotas"]
    ids = [c[0] for c in cores]
    require(host["cpu"] == container["cpu"] and cores and all(c in host["cores"] for c in cores)
            and len(set(ids)) == len(ids) and all(positive(q) for q in quotas)
            and float(env["GAZFLOW_CPU_HOST_CAPACITY"]) == min([len(host["cores"]), *host["quotas"]])
            and env["GAZFLOW_MAX_CONCURRENT_SIMULATIONS"] == "1", "Invalid shared CPU snapshot")
    budget.verify(ids, quotas, env)
    return int(env["RAYON_NUM_THREADS"])


def schedule(campaign):
    """Warm-up pair 0, then AB/BA alternation. Only one varying parameter per comparison."""
    total = campaign_workers(campaign)
    require(campaign["settings"] == SETTINGS and positive(campaign["started_ns"]),
            "Missing or inconsistent campaign configuration")
    pairs, fixed, builds = campaign["pairs"], campaign["fixed_threads"], campaign["builds"]
    require(type(pairs) is int and pairs >= 1 and type(campaign["dedicated"]) is bool
            and (not campaign["dedicated"] or pairs >= 20), "Invalid number of pairs or host class")
    require(all(digest(v) for v in builds.values()) and campaign["rustc"], "Missing build information")
    if fixed is not None:
        require(type(fixed) is int and fixed in LEVELS and fixed <= total and
                set(builds) == {"base", "candidate"} and builds["base"] != builds["candidate"],
                "Two distinct builds at one permitted thread count required")
        comparisons = [("builds", [fixed, fixed])]
    else:
        require(set(builds) == {"base"}, "Scaling requires one binary")
        comparisons = [(f"1v{n}", [1, n]) for n in LEVELS if 1 < n <= total] or [("serial", [1])]
    for name, levels in comparisons:
        for pair in range(pairs + 1):
            order = list(enumerate(levels))
            for index, n in reversed(order) if pair % 2 else order:
                arm = ("base", "candidate")[index]
                yield {"comparison": name, "pair": pair, "arm": arm, "threads": n,
                       "binary": builds[arm if fixed else "base"]}


def identity(row, expected, campaign):
    """Freeze every input, diagnostic and sample fingerprint except measured times."""
    require(row["campaign"] == campaign and all(type(row[k]) is type(v) and row[k] == v
                                               for k, v in expected.items()),
            "Changed resources, order or binary")
    require(all(positive(row[k]) for k in ("peak_rss_kib", "cpu_s", "elapsed_s")),
            "Invalid process usage")
    record = row["record"].copy()
    duration = record.pop("duration_ms")
    require(positive(duration) and duration <= row["elapsed_s"] * 1000 and
            type(record["rayon_threads"]) is int and type(record["worker_budget"]) is int and
            record["study"] == "transient" and record["dataset"] == "GasLib-135" and
            record["scenario"] == "published_flows" and record.pop("rayon_threads") == expected["threads"]
            and record["worker_budget"] == campaign_workers(campaign) and
            record["budget_ms"] == 2000 and record.pop("outcome") ==
            ("within_budget" if duration < 2000 else "over_budget"), "Unexpected D14 setup or outcome")
    detail = record.pop("detail").copy()
    for field, value in (("simulated_seconds", 86400), ("cells", 3533), ("accepted_steps", 288),
                         ("rejected_steps", 0), ("implicit_stages", 1728), ("physical_pipes", 141),
                         ("accepted_mode_changes", 0), ("factorizations", 2)):
        require(detail[field] == value, f"Unexpected trajectory: {field}")
    stations = record["station_commands"]
    require(len(stations) == 29 and all(v["command"] == "forced_bypass" for v in stations.values())
            and detail["station_modes_at_end"] == dict.fromkeys(stations, "bypass")
            and record["pressure_boundaries"], "Station or boundary changed")
    for field in ("max_local_balance_error_kg_s", "max_local_relative_imbalance", "linepack_balance_error_kg"):
        require(type(detail[field]) in (float, int) and math.isfinite(detail[field]),
                f"Invalid balance: {field}")
    timing = detail.pop("timing").copy()
    require(positive(detail.pop("initializer_ms")) and positive(timing.pop("serialization_ms")),
            "Invalid initializer or serialization time")
    calls = timing.pop("calls_ns")
    require(set(calls) == set(PHASES) and all(type(v) is int and v > 0
            for count, ns in calls.values() for v in (count, ns)), "Invalid phase timings")
    inputs = record["input_hashes"]
    require(set(inputs) == {f"GasLib-135.{ext}" for ext in ("net", "cs", "scn")}
            and all(digest(v) for v in (*inputs.values(), record["network_hash"],
                    record["conditions_hash"], detail["terminal_state_hash"], timing["samples_sha256"]))
            and type(timing["sample_bytes"]) is int and timing["sample_bytes"] > 0, "Invalid fingerprint")
    return record, detail, timing, {k: v[0] for k, v in calls.items()}


def summarize(group):
    values = {k: [r[k] for r in group] for k in ("cpu_s", "elapsed_s", "peak_rss_kib")}
    values["duration_ms"] = [r["record"]["duration_ms"] for r in group]
    values["initializer_ms"] = [r["record"]["detail"]["initializer_ms"] for r in group]
    timings = [r["record"]["detail"]["timing"] for r in group]
    values["serialization_ms"] = [t["serialization_ms"] for t in timings]
    for phase in PHASES:
        values[phase + "_ms"] = [t["calls_ns"][phase][1] / 1e6 for t in timings]
    return {"threads": group[0]["threads"], "n": len(group),
            "under_2_s": sum(v < 2000 for v in values["duration_ms"]),
            "metrics": {k: {"median": statistics.median(v), "max": max(v),
                            "p95": sorted(v)[math.ceil(.95 * len(v)) - 1]}
                        for k, v in values.items()}}


def reduce_samples(rows):
    require(rows, "Empty journal")
    campaign = rows[0]["campaign"]
    frozen, groups = None, {}
    for expected, row in zip(schedule(campaign), rows, strict=True):
        observed = identity(row, expected, campaign)
        if frozen is None:
            frozen = observed
        require(frozen == observed, "Full output, diagnostics or data differs from warm-up")
        if row["pair"]:
            groups.setdefault(row["comparison"], {}).setdefault(row["arm"], []).append(row)
    comparisons = {}
    for name, arms in groups.items():
        stats = {arm: summarize(group) for arm, group in arms.items()}
        if "candidate" in stats:
            stats["speedup"] = (stats["base"]["metrics"]["duration_ms"]["median"] /
                                stats["candidate"]["metrics"]["duration_ms"]["median"])
            if name != "builds":
                stats["efficiency"] = stats["speedup"] / stats["candidate"]["threads"]
        comparisons[name] = stats
    total = campaign_workers(campaign)
    return {"decision_eligible": campaign["dedicated"] and "serial" not in comparisons,
            "campaign": campaign, "skipped_threads": [n for n in LEVELS if n > total],
            "samples_sha256": frozen[2]["samples_sha256"], "comparisons": comparisons}


def run(binary, trial, campaign):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
    env.update(SETTINGS, RAYON_NUM_THREADS=str(trial["threads"]),
               GAZFLOW_D14_WORKERS=str(campaign_workers(campaign)))

    def verify():
        require(resources() == campaign["container"], "CPU configuration changed")
        require(sha256(binary.read_bytes()).hexdigest() == trial["binary"], "Build changed")

    verify()
    with tempfile.TemporaryFile() as output:
        start = time.monotonic()
        with subprocess.Popen([str(binary.resolve()), "--bench"], stdout=output, env=env) as proc:
            _, status, usage = os.wait4(proc.pid, 0)
            elapsed = time.monotonic() - start
            proc.returncode = os.waitstatus_to_exitcode(status)
            output.seek(0)
            record = json.load(output)
    verify()
    require((proc.returncode, record["outcome"]) in {(0, "within_budget"), (1, "over_budget")},
            "Incomplete study or unexpected budget outcome")
    return dict(trial, campaign=campaign, record=record, peak_rss_kib=usage.ru_maxrss,
                elapsed_s=elapsed, cpu_s=usage.ru_utime + usage.ru_stime, loadavg=os.getloadavg())


def measure(args):
    programs = {"base": args.binary}
    require(bool(args.candidate) == bool(args.threads), "Use --candidate and --threads together")
    if args.candidate:
        programs["candidate"] = args.candidate
    campaign = {"host": json.loads(args.host.read_text()), "container": resources(),
                "settings": SETTINGS, "started_ns": time.time_ns(),
                "pairs": args.pairs, "dedicated": args.dedicated, "fixed_threads": args.threads,
                "builds": {k: sha256(v.read_bytes()).hexdigest() for k, v in programs.items()},
                "rustc": subprocess.check_output(["rustc", "-Vv"], text=True).strip()}
    if "mode" in campaign["host"] or "GAZFLOW_CPU_SHARE" in os.environ:
        campaign["shared_environment"] = {k: os.environ[k] for k in SHARED_KEYS if k in os.environ}
    campaign_workers(campaign)
    rows = []
    with args.log.open("x") as log:
        for trial in schedule(campaign):
            row = run(programs[trial["arm"] if args.candidate else "base"], trial, campaign)
            log.write(json.dumps(row, allow_nan=False) + "\n")
            log.flush()
            observed = identity(row, trial, campaign)
            if not rows:
                frozen = observed
            require(observed == frozen, "Inputs or results changed")
            rows.append(row)
    return reduce_samples(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    host = commands.add_parser("host", help="Run on the unpinned host before applying Docker limits")
    host.add_argument("--shared", action="store_true", help="Use scripts/cpu/budget.py without pinning")
    commands.add_parser("reduce").add_argument("log", type=Path)
    launch = commands.add_parser("run")
    launch.add_argument("binary", type=Path)
    launch.add_argument("log", type=Path)
    launch.add_argument("--host", type=Path, required=True)
    launch.add_argument("--candidate", type=Path)
    launch.add_argument("--threads", type=int, choices=LEVELS)
    launch.add_argument("--pairs", type=int, default=1)
    launch.add_argument("--dedicated", action="store_true",
                        help="Operator explicitly attests no concurrent work on the benchmark host")
    args = parser.parse_args()
    if args.action == "host":
        result = resources()
        if args.shared:
            result["mode"] = "shared"
        else:
            result.update(proposed_limits(result))
    elif args.action == "reduce":
        result = reduce_samples([json.loads(line) for line in args.log.read_text().splitlines()])
    else:
        result = measure(args)
    print(json.dumps(result, allow_nan=False, indent=2))


if __name__ == "__main__":
    main()
