"""Vérifie le cas et les résultats de lu42, puis relit les temps par paire."""
import json
from pathlib import Path
from statistics import median
import sys


def review(report):
    oracle = json.loads((Path(__file__).parent.parent / "lu42/rapport.json").read_bytes())
    if any(report[k] != oracle[k] for k in ("case_sha256", "selected")):
        raise ValueError("Instantané de transport différent")
    if report["cases"].keys() != oracle["cases"].keys():
        raise ValueError("Cas de transport manquant ou supplémentaire")
    summary = {}
    for name, case in report["cases"].items():
        for key in ("sha256", "mass_kg", "max_component_mol"):
            if case[key] != oracle["cases"][name][key]:
                raise ValueError(f"{name} fronts, écart sur {key}")
        before, after = case["reference"], case["candidate"]
        if any(len(series) != 10 or any(type(t) is not int or t <= 0 for t in series)
               for series in (before, after)):
            raise ValueError("Dix paires de durées positives en microsecondes attendues")
        a, b = median(before), median(after)
        reduction = 100 * (1 - b / a)
        if (case["reference_us"], case["candidate_us"], case["speedup"],
                case["reduction_percent"]) != (a, b, a / b, reduction):
            raise ValueError("Synthèse incohérente avec les durées brutes")
        # lu42/compare.py lance la référence en premier aux indices pairs.
        gains = [100 * (1 - y / x) for x, y in zip(before, after, strict=True)]
        summary[name] = dict(
            reference_us=a, candidate_us=b, reduction_percent=reduction,
            median_paired_reduction_percent=median(gains),
            worst_paired_reduction_percent=min(gains),
            faster=sum(gain > 0 for gain in gains),
            faster_reference_first=sum(gain > 0 for gain in gains[::2]),
            faster_candidate_first=sum(gain > 0 for gain in gains[1::2]),
        )
    return summary


if __name__ == "__main__":
    print(json.dumps(review(json.loads(Path(sys.argv[1]).read_bytes())), indent=2, allow_nan=False))
