"""Use the first B14 acceptance rules on the separate B14-BIS trials."""
import argparse
import json
from pathlib import Path
import re
import sys

from check_active_day import ACTIVE, compare, finite, matrix, report


def checked_rows(rows, scope="all"):
    sizes = {"all": tuple(ACTIVE), "pair": (11, 40), "135": (135,)}[scope]
    records = matrix(rows, sizes)
    normal = {r["size"]: r for r in records if r["variant"] == "nominal"}
    for row in records:
        n = row["size"]
        names = ACTIVE[n]
        outage = row["variant"] == "outage"
        if n == 11 and outage:
            names = names[1:]
        if row.get("active") != list(names):
            raise ValueError(f"Commandes actives inattendues sur {row['size']}, {row['variant']}")
        group = "outage" if outage else "service"
        prefix = "135" if n == 135 else f"{n}-{group}"
        cid = row.get("candidate_id")
        if not isinstance(cid, str) or not re.fullmatch(rf"{prefix}-[0-9]+", cid):
            raise ValueError("Identifiant de réglage absent ou incompatible")
        if (not outage or n == 135) and cid != normal[n]["candidate_id"]:
            raise ValueError("Réglages de référence différents")
        if n in (11, 40):
            anchors = row["anchor_bar"]
            if (len(anchors) != 4 or not all(finite(p) and 0 < p < 70 for p in anchors)
                    or sorted(anchors) != anchors):
                raise ValueError("Pressions de soutien incohérentes")
            if row["settings"]["factor"] != normal[n]["settings"]["factor"]:
                raise ValueError("Facteur de débit différent en indisponibilité")
            if not outage or n == 40:
                for key in ("settings", "anchor_bar"):
                    if row[key] != normal[n][key]:
                        raise ValueError("Consignes de référence différentes")
    return records


def trials(files):
    for path in files:
        with path.open(encoding="utf-8") as log:
            for line in log:
                if m := re.match(r"^(?:test [^ ]+ \.\.\. )?B14-BIS (.*)$", line):
                    yield json.loads(m.group(1))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    parser.add_argument("--scope", choices=("all", "pair", "135"), default="all")
    parser.add_argument("--replay", nargs="+", type=Path)
    args = parser.parse_args()
    try:
        cases = checked_rows(trials(args.logs), args.scope)
        print(f"Campagne distincte B14-BIS, {len(cases)} scénarios examinés.")
        if args.scope != "all":
            print("Contrôle partiel, sans verdict pour l’ensemble de la campagne.")
        status = report(cases)
        if args.replay:
            compare(cases, checked_rows(trials(args.replay), args.scope))
            print("Rejeu identique sur ce périmètre, temps de calcul exclu.")
        return status
    except (ValueError, KeyError, TypeError, OSError, AttributeError) as err:
        print(f"Journal B14-BIS invalide ({err})", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
