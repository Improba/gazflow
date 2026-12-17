"""Require a packed x86-64 kernel and bit-identical results before reporting timings."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import statistics
import subprocess


def require(ok, message):
    if not ok:
        raise ValueError(message)


def kernel(text, header, end):
    lines = text.splitlines()
    starts = [i for i, line in enumerate(lines) if re.search(header, line)]
    require(len(starts) == 1, "Missing or ambiguous continuity_batch symbol")
    start = starts[0]
    stop = next((i for i in range(start + 1, len(lines)) if re.search(end, lines[i])), None)
    require(stop is not None, "Missing kernel end")
    return "\n".join(lines[start:stop])


def proof(ir, asm, packed):
    body = kernel(ir, r"^define .*@.*continuity_batch.*\(", r"^}")
    machine = kernel(asm, r"^[^\s:]*continuity_batch[^\s:]*:", r"^\s*\.size\s+.*continuity_batch")
    require(not re.search(r"\b(fast|reassoc|contract|fmuladd|fma)\b", body)
            and not re.search(r"\bv?f(?:n?madd|n?msub)", machine), "Unexpected FP reassociation")
    widths = {}
    for operation in ("add", "sub", "mul"):
        widths[operation] = sorted({int(w) for w in re.findall(
            rf"\bf{operation} <(\d+) x double>", body)})
        require(bool(widths[operation]) == packed
                and bool(re.search(rf"\bv?{operation}pd\b", machine)) == packed,
                f"Unexpected vectorization of {operation}")
        if not packed:
            require(re.search(rf"\bf{operation} double\b", body)
                    and re.search(rf"\bv?{operation}sd\b", machine), "Missing scalar arithmetic")
    return widths


def schedule():
    for pair in range(5):  # one warm-up pair and four alternating pairs
        for arm in (("auto", "scalar") if pair % 2 else ("scalar", "auto")):
            yield pair, arm


def audit(rows, builds):
    require([(r["pair"], r["arm"]) for r in rows] == list(schedule()), "Incomplete or reordered run")
    first = rows[0]
    require(re.fullmatch("[0-9a-f]{64}", first["results_sha256"]), "Invalid checksum")
    for r in rows:
        require(r["binary"] == builds[r["arm"]] and r["cpu"] == first["cpu"]
                and r["cells"] == 3533 and r["repetitions"] == 2000
                and type(r["elapsed_ns"]) is int and r["elapsed_ns"] > 0
                and r["results_sha256"] == first["results_sha256"], "Build, output or CPU changed")
    result = {"cpu": first["cpu"], "results_sha256": first["results_sha256"]}
    for arm in builds:
        times = [r["elapsed_ns"] / (r["cells"] * r["repetitions"])
                 for r in rows if r["pair"] and r["arm"] == arm]
        result[arm] = {"binary": builds[arm], "median_ns_per_cell": statistics.median(times),
                       "ns_per_cell": times}
    return result


def compare(directory, measure):
    builds, evidence = {}, {}
    for arm in ("scalar", "auto"):
        evidence[arm] = proof((directory / (arm + ".ll")).read_text(),
                              (directory / (arm + ".s")).read_text(), arm == "auto")
        builds[arm] = sha256((directory / arm).read_bytes()).hexdigest()
    require(builds["scalar"] != builds["auto"], "Same executable for both arms")
    journal = directory / "runs.jsonl"
    if measure:
        cpu = min(os.sched_getaffinity(0))

        def pin():
            os.sched_setaffinity(0, {cpu})
            require(os.sched_getaffinity(0) == {cpu}, "Could not pin child")

        with journal.open("x") as stream:
            for pair, arm in schedule():
                binary = directory / arm
                require(sha256(binary.read_bytes()).hexdigest() == builds[arm], "Changed binary")
                row = json.loads(subprocess.check_output([binary], preexec_fn=pin, timeout=30))
                row.update(arm=arm, pair=pair, cpu=cpu, binary=builds[arm])
                stream.write(json.dumps(row, allow_nan=False) + "\n")
                stream.flush()
    return dict(audit([json.loads(line) for line in journal.read_text().splitlines()], builds),
                llvm_packed_lanes=evidence)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--measure", action="store_true")
    args = parser.parse_args()
    print(json.dumps(compare(args.directory.resolve(), args.measure), indent=2))
