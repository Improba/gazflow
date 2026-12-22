"""Appliquer le critère écrit avant rejeu aux quatre journées avec report du défaut de masse."""
from decimal import localcontext
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "regimes54"))
import verifier as prior

PRESSURE_PA, FLOW_KG_S = 0.01, 1e-6
PLANS = ("actual_hold", "actual_quarter")


def rows(path):
    with path.open() as stream:
        for line in stream:
            row = json.loads(line)
            if row["event"] == "sample":
                yield row


def deviation(before, after):
    """Écart maximal entre deux rejeux aux mêmes dates, sur toutes les clés publiées."""
    worst = dict(pressure_pa=0., flow_kg_s=0.)
    count = 0
    for old, new in zip(before, after, strict=True):
        prior.require(old["time_s"] == new["time_s"], "dates différentes")
        for key, name in (("p", "pressure_pa"), ("q", "flow_kg_s")):
            prior.require(old[key].keys() == new[key].keys(), "ouvrages différents")
            worst[name] = max(worst[name], max(abs(x - new[key][k]) for k, x in old[key].items()))
        count += 1
    return dict(worst, steps=count, within=worst["pressure_pa"] <= PRESSURE_PA
                and worst["flow_kg_s"] <= FLOW_KG_S)


def prefix(path):
    """Empreinte des trois premières heures, propre au nouveau schéma."""
    digest = sha256()
    for row in rows(path):
        if row["time_s"] - prior.CUT <= 10800:
            digest.update(prior.hydraulic(row))
    return digest.hexdigest()


def check(before, after, archive, steady, data, dt):
    moved = {plan: deviation(rows(before / f"{plan}.jsonl"), rows(after / f"{plan}.jsonl"))
             for plan in PLANS}
    marks = {prefix(after / f"{plan}.jsonl") for plan in PLANS}
    prior.require(len(marks) == 1, "les deux programmes diffèrent avant toute commande distincte")
    # Le critère 3 remplace l'empreinte de l'ancien schéma. Tout le reste du contrôle est inchangé.
    prior.HYDRAULIC_3H = marks.pop()
    report = prior.audit(after, archive, steady, data, dt)
    report.update(deviation=moved, hydraulic_3h_sha256=prior.HYDRAULIC_3H)
    report["accepted"] = report["validated"] and all(m["within"] for m in moved.values())
    if not report["accepted"]:
        report["scoring"] = None
    return report


if __name__ == "__main__":
    before, after, archive, steady, data = map(Path, sys.argv[1:])
    with localcontext() as ctx:
        ctx.prec = 75
        grids = {str(dt): check(before / str(dt), after / str(dt), archive, steady, data, dt)
                 for dt in (100, 90)}
    accepted = all(g["accepted"] for g in grids.values())
    print(json.dumps(dict(accepted=accepted, grids_s=grids), indent=2, ensure_ascii=False, allow_nan=False))
    sys.exit(0 if accepted else 1)
