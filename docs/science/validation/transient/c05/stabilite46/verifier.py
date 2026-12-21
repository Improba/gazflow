"""Reconstituer les quatre comparaisons, en gardant les deux lots séparés."""
import argparse
import json
from pathlib import Path
import sys
from math import isfinite

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "colonnes45"))
from comparer import review as fronts
from journees import review as days


def audit(folder, final):
    # The historic reader expects candidate, reference, reference, candidate.
    order = ["1-after", "1-before", "2-before", "2-after"]
    paths = [folder / (name + ".json") for name in order]
    data = days(paths)
    times = data["runs"]
    if any(not isfinite(row["elapsed_s"]) or row["elapsed_s"] <= 0 or
           not isinstance(row["peak_rss_kib"], int) or row["peak_rss_kib"] <= 0 for row in times):
        raise ValueError("Mesure de durée ou mémoire incorrecte")
    if final:
        data["runs"] = [times[i] for i in [1, 0, 3, 2]]
        data["order"] = ["avant", "apres", "apres", "avant"]
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("melange", type=Path)
    parser.add_argument("transport", type=Path)
    args = parser.parse_args()
    report = {}
    for case, folder in (("melange", args.melange), ("transport", args.transport)):
        report[case] = {
            "fronts": fronts(json.loads((HERE / (case + ".json")).read_text())),
            "journees": audit(folder, case == "transport"),
        }
    print(json.dumps(report, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
