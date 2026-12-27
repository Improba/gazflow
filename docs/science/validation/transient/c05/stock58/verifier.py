"""Contrôler hors moteur les témoins non corrigés et les journées à consignes recalées."""
import argparse
import json
from pathlib import Path
import sys

from piloter import audit, campaign
from reglage import BASE, baseline, ref


def controls(archive, seeds, days):
    """Réexaminer les quatre témoins à 300 s et vérifier les empreintes des trois grilles fines."""
    network = ref.prior.load(archive)
    results = []
    for code in ref.CODES:
        program = ref.inputs(archive, seeds, code)
        for law in ref.LAWS:
            stocks = {}
            for grid in ref.GRIDS:
                key = f"j{code}-{grid}-{law}.json"
                path = days / key
                published = BASE[code]["days"][key]
                ref.check(ref.digest(path) == published["sha256"], "témoin différent")
                stocks[str(grid)] = published["stock_change_kg"]
            path = days / f"j{code}-300-{law}.json"
            row = audit(archive, network, json.loads(path.read_bytes()), code, law, program)
            old = baseline(code, law)
            ref.check(row["stock_change_kg"] == old["stock_change_kg"] and
                      row["gates"] == old["gates"] and row["gates"]["limits_and_mass"] and
                      not row["gates"]["inventory_within_1kg"], "contre-épreuve non reproduite")
            results.append(dict(code=code, law=law, fixed_stock_change_kg_by_grid_s=stocks,
                                gates_300_s=row["gates"]))
    return results


def verify(archive, seeds, days, root):
    report = dict(historical_controls=controls(archive, seeds, days))
    if root is not None:
        runs = [campaign(archive, seeds, root, code, law)
                for code in ref.CODES for law in ref.LAWS]
        ref.check(all(r["provenance"] == runs[0]["provenance"] for r in runs),
                  "campagnes de recalage différentes")
        final = [(run["trials"] or [run["baseline"]])[-1] for run in runs]
        report.update(runs=runs, all_restored=all(r["restored"] for r in runs),
                      all_gates_pass=all("gates" in row and all(row["gates"].values())
                                         for row in final))
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("seeds", type=Path)
    parser.add_argument("days", type=Path)
    parser.add_argument("root", type=Path, nargs="?", help="omettre pour les témoins seuls")
    args = parser.parse_args()
    result = verify(args.archive, args.seeds, args.days, args.root)
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if args.root is None or result["all_gates_pass"] else 1)
