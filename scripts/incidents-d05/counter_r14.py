"""Contradictions injectées sur copies en mémoire des pièces d’un rejeu R14."""
import argparse
from copy import deepcopy
from pathlib import Path
import sys
from unittest.mock import patch

from clock_r14 import HERE, freeze, load, require


def rejected(function, name):
    try:
        function()
    except ValueError:
        return
    raise AssertionError(f"contradiction acceptée, {name}")


def check(folder, repo):
    sys.path.insert(0, str(repo.resolve() / "scripts/incidents-d05"))
    import check_clock_r14 as c
    frozen, protocol = freeze(repo)
    c.verify(folder, frozen, protocol)
    index, data, full, prefix = c.check_pieces(folder, frozen, protocol)
    checked = []
    for key in frozen["reject"]:
        changed = deepcopy(index)
        changed["returncodes"][key] = 0
        with patch.object(c, "load", return_value=changed):
            rejected(lambda: c.check_pieces(folder, frozen, protocol), key)
        checked.append(key)
    changes = [
        ("grille manquante", 0, 10, "utc_ms", 660000),
        ("heure décimale", 1, 5, "utc_ms", 300000.0),
        ("pression pendant panne", 0, 11, "pressure_observable", True),
        ("perte cachée inventée", 0, 11, "alarms", [{"kind":"simulated_loss","location":None}]),
        ("fausse alerte effacée", 0, 16, "alarms", []),
        ("bilan indisponible au retour", 1, 5, "balances", {"aval":{}}),
        ("interruption d’épisode", 0, 6, "alarms", []),
        ("ambiguïté jamais levée", 0, 6, "alarms", full["runs"][0]["assessments"][4]["alarms"]),
        ("reprise trop rapide", 1, 6, "alarms", full["runs"][1]["assessments"][7]["alarms"]),
        ("bilan altéré", 1, 7, "balances", full["runs"][1]["assessments"][9]["balances"]),
    ]
    for name, run, step, field, value in changes:
        bad = deepcopy(full)
        bad["runs"][run]["assessments"][step][field] = value
        rejected(lambda: c.check_scores(frozen, protocol, data, bad, prefix), name)
        checked.append(name)
    bad = deepcopy(prefix)
    bad["runs"][0]["assessments"][-1]["alarms"] = []
    rejected(lambda: c.check_scores(frozen, protocol, data, full, bad), "fuite depuis le futur")
    checked.append("fuite depuis le futur")
    # Identical ID and correct place do not suffice across two disjoint episodes.
    event = {"alarm":{"first_utc_ms":60,"last_utc_ms":120},
             "annotation":{"end_utc_ms":300,"place":"aval"}}
    where = {60:{"resolved":None},120:{"resolved":None},240:{"resolved":"aval"}}
    require(c.resolution(event, where, 60) is None, "résolution empruntée à une autre alarme")
    checked.append("résolution empruntée")
    print(f"{len(checked)} contre-épreuves R14 réussies sur les diagnostics fournis")


def historical(repo, archives, d10):
    sys.path.insert(0, str(repo.resolve() / "scripts/d10"))
    from compare_r14 import review
    evidence = load(d10)
    review(repo, archives, evidence)
    for name in ("frames", "missed_fully_unobservable", "false_alarm_events"):
        wrong = deepcopy(evidence)
        wrong["simulations"]["D05"]["total"]["simulated_loss"][name] += 1
        rejected(lambda: review(repo, archives, wrong), name)
    wrong = deepcopy(evidence)
    wrong["simulations"]["D01_H2_SimNet"]["physical_validation"] = "validated"
    rejected(lambda: review(repo, archives, wrong), "statut H₂-SimNet")
    print("4 contre-épreuves D10 réussies sur les pièces historiques")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=HERE)
    parser.add_argument("--archives", type=Path)
    parser.add_argument("--d10", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    if (args.archives is None) != (args.d10 is None):
        parser.error("--archives et --d10 doivent être fournis ensemble")
    check(args.folder, args.repo)
    if args.archives is not None:
        historical(args.repo, args.archives, args.d10)
