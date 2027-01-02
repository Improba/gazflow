"""Report absolute scales in the generated study without defining new acceptance limits."""

import argparse
import json
from pathlib import Path
from statistics import median

import paired88
import score


def unpack(row, data):
    _, pressure, flow, mass = row
    return {"Pa": {n: p-3e6 for n, p in pressure.items()},
            "kg/s": {(e["id"], e[side]): flow[e["id"]][i]
                     for e in data["network"]["edges"]
                     for i, side in enumerate(("from", "to"))},
            "kg": {"inventory": mass}}


def study(control, comparison=None):
    cases = score.inputs()
    score.score(control)
    if comparison is not None:
        paired88.evaluate(comparison, "Verify")

    def baselines(runs):
        return {r["id"]: r["rows"] for r in runs if r["change"] == "baseline"}

    rows = baselines(control)
    other = baselines(comparison) if comparison is not None else None
    results = {}
    for name, case in cases.items():
        ref = score.loop.reference(case, 8)
        m0 = ref[0][2]
        observed = [unpack(r, case) for r in rows[name]]
        verified = [unpack(r, case) for r in other[name]] if other else None
        metrics = {}
        if len(observed) != len(ref) or (verified is not None and len(verified) != len(ref)):
            raise ValueError(f"{name}: incomplete time series")
        for i, (p, q, m) in enumerate(ref):
            for unit, values in (("Pa", p), ("kg/s", q), ("kg", {"inventory": m})):
                item = metrics.setdefault(unit, dict(peak_from_rest=0., max_error=0.))
                for key, exact in values.items():
                    value = observed[i][unit][key]
                    rise = exact - (m0 if unit == "kg" else 0.)
                    item["peak_from_rest"] = max(item["peak_from_rest"], abs(rise))
                    if abs(value-exact) > item["max_error"]:
                        item.update(max_error=abs(value-exact), time_s=i/8, probe=key,
                                    exact_from_rest=rise, computed_from_rest=value - (m0 if unit == 'kg' else 0.))
                    if verified is not None:
                        diff = abs(verified[i][unit][key]-value)
                        item["max_policy_change"] = max(item.get("max_policy_change", 0.), diff)
        # Compare like quantities at the scale of this graph, without rescaling
        # tiny local excursions into a system-wide acceptance criterion.
        for item in metrics.values():
            item["error_over_graph_peak"] = item["max_error"]/item["peak_from_rest"]
        probe = metrics["Pa"]["probe"]
        metrics["Pa"]["minimum_at_worst_probe"] = {
            "reference": min(p[probe] for p, _, _ in ref),
            "solver": min(s["Pa"][probe] for s in observed),
        }
        metrics["kg"].update(initial=m0, error_over_initial=metrics["kg"]["max_error"]/m0)
        results[name] = metrics
    return results


def describe(results):
    report = {}
    for unit in ("Pa", "kg/s", "kg"):
        group = [r[unit] for r in results.values()]
        summary = report[unit] = {}
        for key in ("max_error", "error_over_graph_peak", "error_over_initial", "max_policy_change"):
            if key in group[0]:
                values = [g[key] for g in group]
                summary[key] = [min(values), median(values), max(values)]
        worst = max(results, key=lambda n: results[n][unit]["max_error"])
        summary["worst"] = {worst: results[worst][unit]}
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", type=Path)
    args = parser.parse_args()
    pair = score.records(args.verify) if args.verify else None
    data = study(score.records(score.HERE / "trace.log.gz"), pair)
    print(json.dumps(describe(data), indent=2, allow_nan=False))
