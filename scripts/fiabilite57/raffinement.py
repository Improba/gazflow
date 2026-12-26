"""Report pressure margins for a single local Rust refinement campaign (SI)."""
import argparse
import json
from pathlib import Path
import sys

from decision import number, require, unique


def margins(campaign, node, side, limit):
    """Report observed margins only. An exhausted budget is never a certificate."""
    require(side in ("min", "max") and number(limit) > 0, "borne invalide")
    rows = []
    issues = []
    stop = campaign["stop"]["reason"]
    if stop != "no_marks":
        issues.append(stop)
    runs = campaign["runs"]
    require(len(campaign["differences"]) == max(0, len(runs) - 1), "comparaisons absentes")
    if len(runs) < 3:
        issues.append("moins de trois grilles")
    identity = None
    previous = None
    for i, replay in enumerate(runs):
        series = replay["series"]
        samples = series["samples"]
        require(samples and len(samples) == number(series["accepted_steps"]),
                "historique filtré")
        stamp = series["model_stamp"]
        conditions = (stamp["network_sha256"], stamp["version"], stamp["model_options"],
                      samples[-1]["time_s"])
        require(identity is None or identity == conditions, "études incompatibles")
        identity = conditions
        if series.get("station_switch_intervals") or series.get("conditional_monitoring", {}).get(
                "unresolved_intervals"):
            issues.append(f"bascule à examiner sur la grille {i}")
        last = 0
        values = {}
        for sample in samples:
            t = number(sample["time_s"])
            p = number(sample["values"]["state"]["pressure_pa_abs"][node])
            require(t > last and p > 0, "date ou pression invalide")
            values[t] = p
            last = t
        sign = 1 if side == "min" else -1
        worst = min(values, key=lambda t: sign * values[t])
        row = dict(cells=replay["cells"], steps=len(samples), time_s=worst,
                   margin_pa=sign * (values[worst] - limit))
        if previous is not None:
            common = previous.keys() & values.keys()
            d = campaign["differences"][i-1]
            require(len(common) == d["common_times"], "dates communes incohérentes")
            delta = max(abs(previous[t] - values[t]) for t in common)
            require(delta <= number(d["max_node_pressure_pa"]) + 1e-7, "écart incohérent")
            row.update(common_times=len(common), observed_change_pa=delta)
        rows.append(row)
        previous = values
    return dict(node=node, side=side, limit_pa_abs=limit, stop=stop,
                grids=rows, coverage_issues=issues)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("campaign", type=Path)
    parser.add_argument("node")
    parser.add_argument("side", choices=["min", "max"])
    parser.add_argument("limit_pa_abs", type=float)
    args = parser.parse_args()
    try:
        data = json.loads(args.campaign.read_bytes(), object_pairs_hook=unique)
        report = margins(data, args.node, args.side, args.limit_pa_abs)
        print(json.dumps(report, indent=2, allow_nan=False, ensure_ascii=False))
        return 3 if report["coverage_issues"] else 0
    except (OSError, KeyError, ValueError, TypeError, OverflowError) as exc:
        print(f"Campagne invalide ({exc})", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
