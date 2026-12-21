"""Comparer le pilotage et le témoin C05 sous les mêmes limites d'étude."""
import argparse
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "echelle40"
sys.path.insert(0, str(BASE))
from audit import check, day_summary, evaluate, Q_TOL


def read(path):
    return json.loads(path.read_text())


def extrema(values):
    return [min(values), max(values)]


def compare(day, expected_actions, *, compensated=False):
    """Réutiliser le verdict historique, séparer le stock et les limites publiées."""
    if "initializer_refusal" in day:
        return day_summary(day)
    check(len(expected_actions) == 24 and day["actions"] == expected_actions,
          "commandes différentes de la fiche")
    report = day_summary(day)
    reference = read(BASE / "resultats.json")["day"]
    initial = (read(HERE / "stocks.json")["stocks_kg"][0] if compensated
               else reference["initial_mass_kg"])
    check(day["initial_mass_kg"] == initial, "stock initial différent")
    steps = day["steps"]
    if not steps:
        return report
    for step in steps:
        check(all(type(step[k]) is int and 0 <= step[k] <= n for k, n in (
            ("high_nodes", 4197), ("low_nodes", 4197), ("original_high_nodes", 4197),
            ("high_pipes", 3537))), "décompte de pression invalide")
        check(0 <= step["original_high_nodes"] - step["high_nodes"] <= 38,
              "décompte des plafonds d'origine incohérent")
        check(math.isfinite(step["q_1_kg_s"]), "débit du régulateur 1 non fini")
    last = steps[-1]
    report.update(
        original_high_nodes=extrema([s["original_high_nodes"] for s in steps]),
        original_outside_pressure=sum(bool(s["original_high_nodes"] or s["low_nodes"]
                                           or s["high_pipes"]) for s in steps),
        range_1_kg_s=extrema([s["q_1_kg_s"] for s in steps]),
        original_below_minimum_1=sum(s["q_1_kg_s"] < -Q_TOL for s in steps),
        study_below_minimum_1=sum(s["q_1_kg_s"] < -1. - Q_TOL for s in steps),
        range_stock_change_kg=extrema([s["linepack_kg"] - day["initial_mass_kg"] for s in steps]),
        schedule_sha256=day["schedule_sha256"],
        peak_rss_kib=day.get("peak_rss_kib"),
        fewer_pressure_violations=(report["completed"] and
                                   report["steps_outside_pressure"] < reference["steps_outside_pressure"]),
        closer_to_initial_stock=(report["completed"] and
                                 abs(report["stock_change_kg"]) < abs(reference["stock_change_kg"])),
    )
    if "p_309_pa" in steps[0]:
        report.update(range_309_pa=extrema([s["p_309_pa"] for s in steps]),
                      range_677_pa=extrema([s["p_677_pa"] for s in steps]))
        for s in steps:
            check(math.isfinite(s["p_309_pa"]) and math.isfinite(s["p_677_pa"]),
                  "pression non finie")
            check(s["p_309_pa"] >= 5001325. - 1. or s["low_nodes"],
                  "minimum de la sortie 309 non compté")
            check(s["p_677_pa"] <= 5300000. + 1. or s["high_nodes"],
                  "plafond de la sortie 677 non compté")
    if report["completed"]:
        check(last["t_s"] == 86400., "journée incomplète")
    if "shooting" in day:
        report["shooting"] = day["shooting"]
    return report


def analyse(folder, doc, expected_actions, *, compensated=False):
    baseline = read(BASE / "resultats.json")["stationary"]
    check(doc["adjustments"] == read(BASE / "bornes.json"), "modification des limites d'étude")
    check(doc["stamp"]["network_sha256"] == baseline["network_sha256_edited"]
          and doc["stamp"]["boundaries_sha256"] == baseline["conditions_sha256"],
          "réseau ou conditions de départ différents")
    checked = evaluate(folder, doc)
    check(checked["accepted"] and checked["original_counts"] == baseline["original_limit_violations"],
          "état de départ inadmissible ou écarts d'origine différents")
    return compare(doc["day"], expected_actions, compensated=compensated)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("resultat", type=Path)
    parser.add_argument("commandes", type=Path)
    parser.add_argument("--verdict", action="store_true")
    parser.add_argument("--stock-compense", action="store_true",
                        help="Contrôler le stock initial du moteur avec somme compensée")
    args = parser.parse_args()
    report = analyse(args.corpus, read(args.resultat), read(args.commandes),
                     compensated=args.stock_compense)
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))
    if args.verdict and not report["pressure_mass_and_coverage"]:
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
