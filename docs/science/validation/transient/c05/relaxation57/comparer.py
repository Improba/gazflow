"""Comparer deux campagnes contrôlées à pas maximal identique, nœuds figés inclus."""
import argparse
from hashlib import sha256
import json
from pathlib import Path

from controler import CODES, GRIDS, HOURS, LAWS, campaign, check, compare


def extract(folder, case, key):
    """Relire les pressions sur les traces vérifiées, sans mélanger deux exécutions."""
    row = case["days"][key]
    check(row["status"] == "complete", f"journée incomplète ou refusée {key}")
    raw = (folder / key).read_bytes()
    check(sha256(raw).hexdigest() == row["sha256"], f"trace modifiée {key}")
    steps = json.loads(raw)["day"]["steps"]
    hours = {s["t_s"]: s["p"] for s in steps if "p" in s}
    check(sorted(hours) == HOURS, "couverture horaire")
    return (row, hours), steps[0]["t_s"]


def differences(before, after, baseline, current):
    check(before["inputs_sha256"] == after["inputs_sha256"], "manifestes différents")
    check(before["requested_codes"] == after["requested_codes"] and
          before["grids_s"] == after["grids_s"], "campagnes différentes")
    results = {}
    for code in before["requested_codes"]:
        a, b = before["cases"][code], after["cases"][code]
        check(a["initial_sha256"] and a["initial_sha256"] == b["initial_sha256"],
              f"état initial différent {code}")
        for grid in before["grids_s"]:
            for law in LAWS:
                key = f"j{code}-{grid}-{law}.json"
                old, t0 = extract(baseline, a, key)
                new, t1 = extract(current, b, key)
                delta = compare(old, new)
                check(delta["all_nodes"]["compared"] == 4197 * 24, "couverture nodale")
                results[key] = dict(before_sha256=old[0]["sha256"], after_sha256=new[0]["sha256"],
                                    first_step_before_s=t0, first_step_after_s=t1, **delta)
    check(results, "aucune comparaison")
    return dict(inputs_sha256=before["inputs_sha256"], after_minus_before=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "seeds", "baseline", "current"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--grids", type=int, choices=range(1, 5), default=4)
    args = parser.parse_args()
    reports = [campaign(args.archive, args.seeds, folder, CODES, GRIDS[:args.grids], False)
               for folder in (args.baseline, args.current)]
    result = differences(*reports, args.baseline, args.current)
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))


if __name__ == "__main__":
    main()
