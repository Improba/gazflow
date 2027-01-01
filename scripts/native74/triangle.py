"""Run or compare the preregistered native triangle replicates. Standard library only."""
import argparse
import hashlib
import itertools
import json
import math
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
INPUT = ROOT / "docs/science/validation/transient/osiadacz_triangle/reference-input.json"
DIGEST = hashlib.sha256(INPUT.read_bytes()).hexdigest()
MACHINES = {"aarch64": "ARM64", "x86_64": "X64"}
CASES = list(itertools.product(("colebrook", "constant_0.012"),
                               ((1, 180), (1, 90), (10, 180), (20, 180), (20, 90))))
# Convert to SI pressure before measuring spreads. Standard volumes retain the input basis.
FIELDS = {"p2_bar_abs": (1e5, "Pa"), "p3_bar_abs": (1e5, "Pa"),
          "linepack_kg": (1, "kg"), "balance_kg": (1, "kg"),
          **{key: (1, "Sm3/s") for key in ("entry_1_sm3_s", "pipe_1_sm3_s",
                                           "pipe_2_sm3_s", "pipe_3_sm3_s")}}
LIMITS = {"Pa": 1e-3, "Sm3/s": 1e-6, "kg": 1e-4}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def number(x):
    require(type(x) in (float, int) and math.isfinite(x), "expected a finite number")
    return x


def signals(rows):
    require(len(rows) == len(CASES), "incomplete grid series")
    for row, (law, (cells, dt)) in zip(rows, CASES):
        require((row["friction"], number(row["segments_per_pipe"]), number(row["dt_s"]))
                == (law, cells, dt) and row["input_sha256"] == DIGEST, "wrong case or input")
        require(number(row["accepted_steps"]) == 86400 // dt and number(row["rejected_steps"]) == 0,
                "unexpected step history")
        require(0 <= number(row["max_balance_kg"]) <= 1e-5, "mass defect")
        require(len(row["samples"]) == 49, "missing samples")
        rho = number(row["rho_std_kg_m3"])
        require(rho > 0, "standard density")
        for i, sample in enumerate(row["samples"]):
            require(number(sample["time_s"]) == i * 1800, "unaligned sample")
            require(abs(number(sample["balance_kg"])) <= row["max_balance_kg"], "mass history")
            require(number(sample["linepack_kg"]) > 0 and
                    abs(number(sample["linepack_msm3"]) * 1e6 * rho - sample["linepack_kg"]) <= 1e-6,
                    "inconsistent inventory")
            for key, (scale, unit) in FIELDS.items():
                value = scale * number(sample[key])
                require(unit != "Pa" or value > 0, "absolute pressure")
                yield unit, value


def check(reports, revision, paired=True):
    require(re.fullmatch("[0-9a-f]{40}", revision), "expected the full commit ID")
    expected = set(MACHINES) if paired else {reports[0]["machine"]}
    require(len(reports) == len(expected) and {r["machine"] for r in reports} == expected,
            "missing or duplicate host")
    timings, traces, systems = {}, [], {}
    for report in reports:
        machine = report["machine"]
        require(report["revision"] == revision and report["runner"] == MACHINES[machine]
                and report["rustc"].startswith("rustc 1.88.0 ")
                and report["rustc"] == reports[0]["rustc"], "incompatible host or build")
        systems[machine] = report["system"]
        times = report["process_s"]
        require(len(times) == 6 and all(number(t) > 0 for t in times)
                and len(report["runs"]) == 6, "expected warm-up and five repetitions")
        timings[machine] = dict(warmup=times[0], median=statistics.median(times[1:]),
                               minimum=min(times[1:]), maximum=max(times[1:]), measured=times[1:])
        for rows in report["runs"]:
            traces.append(signals(rows))
    maxima = dict.fromkeys(LIMITS, 0.0)
    for column in zip(*traces, strict=True):
        unit = column[0][0]
        values = [value for _, value in column]
        maxima[unit] = max(maxima[unit], max(values) - min(values))
    residual = max(row["max_balance_kg"] for r in reports for rows in r["runs"] for row in rows)
    result = dict(revision=revision, input_sha256=DIGEST, process_s=timings,
                  systems=systems, rustc=reports[0]["rustc"],
                  max_spread=maxima, max_balance_kg=residual, paired=paired)
    print(json.dumps(result, indent=2))
    require(all(gap <= LIMITS[key] for key, gap in maxima.items()), "numerical spread")
    return result


def system_info(binary):
    # /proc/cpuinfo on Linux Arm may identify a part number instead of a model.
    info = {}
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        key, _, value = line.partition(":")
        if key.strip() in {"model name", "CPU implementer", "CPU part", "Hardware"}:
            info.setdefault(key.strip(), value.strip())
    limit = Path("/sys/fs/cgroup/cpu.max")
    return dict(cpu=info, kernel=platform.release(), affinity=len(os.sched_getaffinity(0)),
                cpu_max=limit.read_text().strip() if limit.exists() else None,
                rayon=1, binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest())


def measure(binary, revision, output):
    machine = platform.machine()
    rustc = subprocess.check_output(["rustc", "--version"], text=True).strip()
    require(platform.system() == "Linux" and machine in MACHINES, "unsupported host")
    runner = os.environ.get("RUNNER_ARCH", MACHINES[machine])
    report = dict(machine=machine, runner=runner, rustc=rustc, revision=revision,
                  system=system_info(binary), runs=[], process_s=[])
    for _ in range(6):
        start = time.perf_counter_ns()
        raw = subprocess.check_output([binary, INPUT], env={**os.environ, "RAYON_NUM_THREADS": "1"})
        report["process_s"].append((time.perf_counter_ns() - start) / 1e9)
        report["runs"].append([json.loads(line) for line in raw.splitlines()])
    output.write_text(json.dumps(report, separators=(",", ":"), allow_nan=False) + "\n")
    check([report], revision, paired=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("reports", type=Path, nargs="+")
    parser.add_argument("--binary", type=Path)
    args = parser.parse_args()
    if args.binary:
        if len(args.reports) != 1:
            parser.error("supply one output file")
        measure(args.binary.resolve(), args.revision, args.reports[0])
    else:
        check([json.loads(path.read_text()) for path in args.reports], args.revision)
