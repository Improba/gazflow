"""Rescore paired runs with the original 78 scorer and attach solver work."""
import argparse
import json
from pathlib import Path

import score


def evaluate(rows, policy):
    for record in rows:
        if record.get("newton_policy") != policy or record.get("relative_tolerance") != 1e-8:
            raise ValueError(f"unexpected policy or tolerance for {policy}")
        if "error" not in record:
            work = record.get("factorizations")
            if type(work) is not int or work < 0:
                raise ValueError("invalid factorization count")
    result = score.score(rows)
    for record in rows:
        if "error" not in record:
            result[record["id"]][record["change"]]["factorizations"] = record["factorizations"]
    return result


def comparison(pair):
    """Keep unknown pairs separate from both passes and failed comparisons."""
    header = ("| Policy | Change | Available | Within gap budgets | Pressure (Pa) | "
              "Flow (kg/s) | Mass (kg) |")
    lines = [header, "|---|---|---:|---:|---:|---:|---:|"]
    for policy, result in pair.items():
        for change in score.CHANGES[1:]:
            pairs = [case[change]["gap"] for case in result.values() if "gap" in case[change]]
            passed = sum(not score.assess(gap, score.GAPS) for gap in pairs)
            peaks = [f"{max(g[k] for g in pairs):.3g}" if pairs else "n/a" for k in score.GAPS]
            lines.append(f"| {policy} | {change} | {len(pairs)} | {passed} | "
                         + " | ".join(peaks) + " |")
    return "\n".join(lines)


def summarize(policy, result):
    runs = [run for case in result.values() for run in case.values()]
    complete = [run for run in runs if "factorizations" in run]
    analytical = [run["analytical"] for run in complete if "analytical" in run]
    work = sum(run["factorizations"] for run in complete)
    failed = sum(len(a["failed"]) for a in analytical)
    signals = sum(a["signals"] for a in analytical)
    print(f"{policy}: {len(complete)}/{len(runs)} complete, {work} factorizations, "
          f"{failed}/{signals} free signals over budget")
    if complete:
        print({k: max(run["audit"][k] for run in complete) for k in score.AUDIT})
    print(score.summary(result).split("\n\n")[1])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("auto", type=Path)
    parser.add_argument("refine", type=Path)
    parser.add_argument("--summary", action="store_true")
    args = parser.parse_args()
    pair = {key: evaluate(score.records(path), key)
            for key, path in [("Auto", args.auto), ("Refine", args.refine)]}
    if args.summary:
        print(comparison(pair))
        for name, result in pair.items():
            summarize(name, result)
    else:
        print(json.dumps(pair, indent=2, allow_nan=False))
    raise SystemExit(int(any(run["failed"] for result in pair.values()
                             for case in result.values() for run in case.values())))
