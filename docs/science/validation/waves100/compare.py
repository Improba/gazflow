"""Audit the complete matched-work experiment, retaining negative verdicts."""
import json
from pathlib import Path
import statistics
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "generated78"))
import score

ARMS = (("tr_bdf2", 8), ("tr", 16), ("tr", 8))


def compare(path):
    cases = score.inputs()
    original = list(cases)
    transfer = [json.loads(line) for line in (HERE / "transfer.jsonl").read_text().splitlines()]
    if [c["id"] for c in transfer] != ["fork", "bridge"]:
        raise ValueError("unexpected transfer set")
    cases.update({c["id"]: c for c in transfer})
    results = {arm: {} for arm in ARMS}
    for line in path.read_text().splitlines():
        if "W100 " not in line:
            continue
        r = json.loads(line.split("W100 ", 1)[1], object_pairs_hook=score.unique)
        name = r["id"]
        group = results[r["method"], r["hz"]]
        if name in group or any(not 0 <= r[k] <= 1e-7 for k in ("step_kg", "cumulative_kg")):
            raise ValueError("duplicate or unbalanced trace")
        case = score.explicit_leaves(cases[name])
        rows = r["rows"]
        item = score.loop.score(case, rows)
        for key in ("step_kg", "cumulative_kg", "factors"):
            item[key] = r[key]
        if name == "tree-0-pulse":
            exact = score.loop.reference(case, 8)
            ref, t_ref = min((p["n4"]+3e6, i/8) for i, (p, _, _) in enumerate(exact))
            p_min, t_min = min((p["n4"], t) for t, p, _, _ in rows)
            item["low_pressure"] = dict(ref_pa=ref, ref_s=t_ref, sample_pa=p_min,
                                        sample_s=t_min, gap_mbar=abs(ref-p_min)/100)
        group[name] = item
    if any(group.keys() != cases.keys() for group in results.values()):
        raise ValueError("missing traces")
    return results, original


def report(results, original):
    base = results[ARMS[0]]
    for arm, group in results.items():
        subset = [group[n] for n in original]
        print(arm, "failed signals", sum(len(r["failed"]) for r in subset),
              "/", sum(r["signals"] for r in subset),
              "inventory failures", sum(r["inventory_kg"] > .001 for r in subset),
              "passed", sum(r["passed"] for r in subset))
        for unit in ("Pa", "kg/s"):
            values = [r["maximum"][unit] for r in subset]
            print(unit, "median", statistics.median(values), "worst", max(values),
                  "worse than TR-BDF2", sum(group[n]["maximum"][unit] >
                                            base[n]["maximum"][unit] for n in original))
        for key in ("inventory_kg", "overshoot", "step_kg", "cumulative_kg"):
            print(key, "max", max(r[key] for r in subset))
        print("factorizations", sum(r["factors"] for r in subset))
        print("tree-0-pulse", group["tree-0-pulse"]["low_pressure"])
        for name in ("fork", "bridge"):
            r = group[name]
            print(name, r["maximum"], r["inventory_kg"], r["overshoot"],
                  len(r["failed"]), "/", r["signals"], r["factors"], r["passed"])


if __name__ == "__main__":
    data, names = compare(Path(sys.argv[1]))
    report(data, names)
    if not all(r["passed"] for r in data["tr", 16].values()):
        sys.exit("Trapezoidal stage at 16 Hz does not pass all screens")
