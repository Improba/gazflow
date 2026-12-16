#!/usr/bin/env python3
"""Check C07 replay reports and optionally export the 76-combination GasLib journal."""
import argparse
import csv
import json
from pathlib import Path


def load(path):
    with path.open(encoding="utf-8") as file:
        return json.load(file)


def require(condition, context):
    if not condition:
        raise ValueError(context)


def check_synthetic(directory):
    mixed, native, missing = [
        {row["case"]: row for row in load(directory / f"{name}.json")}
        for name in ("mixed", "reference", "unavailable")
    ]
    expected = {
        "nominal": (12, 2, 15, 12, 1),
        "indisponibilite": (15, 1, 15, 15, 1),
        "contre-exemple": (None, 2, None, None, 2),
        "aucune-machine": (None, 0, None, None, 0),
        "repli-apres-rejet": (15, 2, 15, 15, 2),
        "nominal-valve": (12, 4, 12, 12, 4),
    }
    require(mixed.keys() == native.keys() == missing.keys() == expected.keys(), "scénarios")
    for case, (exhaustive, count, bounded, ranked, replays) in expected.items():
        row = mixed[case]
        require((row["exhaustive_cost"], row["exhaustive_replays"],
                 row["equal_budget_reference_cost"], row["ranked_cost"], row["ranked_replays"])
                == (exhaustive, count, bounded, ranked, replays), case)
        require(native[case]["ranked_cost"] == missing[case]["ranked_cost"] == bounded, case)
        require(native[case]["ranked_attempts"] == missing[case]["ranked_attempts"], case)
        for attempt in row["ranked_attempts"]:
            require(attempt["origin"] == "ranking", case)
        if replays:
            require(missing[case]["diagnostic"] and missing[case]["proposals"] == 1, case)
    require(mixed["aucune-machine"]["domain_empty"], "domaine vide")
    for case, statuses in {
        "contre-exemple": ["not_found", "not_found"],
        "repli-apres-rejet": ["not_found", "verified"],
        "nominal-valve": ["not_found", "not_found", "verified", "verified"],
    }.items():
        require([row["status"] for row in mixed[case]["ranked_attempts"]] == statuses, case)


def gaslib_journal(document):
    require(document["nomination"] == "nomination_mild_618", "nomination")
    report = document["report"]
    attempts = report["attempts"]
    require(report["examined"] == len(attempts) == 76, "les 76 combinaisons attendues")
    require(not report["discovery_truncated"] and not report["configurations_remaining"],
            "parcours des combinaisons")
    require(len({tuple(sorted(attempt["choices"].items())) for attempt in attempts}) == 76,
            "combinaisons dupliquées")
    return [
        (i, attempt["choices"]["dG_1"], attempt["choices"]["dG_2"],
         str(attempt["verified"]).lower(), attempt["scaled_violation_sum"], attempt["reason"])
        for i, attempt in enumerate(attempts, start=1)
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", type=Path)
    parser.add_argument("--journal", type=Path)
    args = parser.parse_args()
    check_synthetic(args.reports)
    for name in ("gaslib11-jour", "gaslib11-pointe", "gaslib40"):
        report = load(args.reports / f"{name}.json")["report"]
        require(report["outcome"]["verdict"] == "feasible"
                and any(attempt["verified"] for attempt in report["attempts"]), name)
    rows = gaslib_journal(load(args.reports / "gaslib582.json"))
    if args.journal:
        with args.journal.open("w", encoding="utf-8", newline="") as file:
            writer = csv.writer(file, lineterminator="\n")
            writer.writerow(("ordinal", "dG_1", "dG_2", "verified", "scaled_violation_sum", "reason"))
            writer.writerows(rows)
    print("C07 : six témoins, trois rejeux GasLib-11/40 et 76 combinaisons mild_618 contrôlés.")


if __name__ == "__main__":
    main()
