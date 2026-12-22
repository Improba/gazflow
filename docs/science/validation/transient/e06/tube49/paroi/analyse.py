"""Contrôle des 816 baisses du tube, en bar, aux dates de la campagne CLI."""
from argparse import ArgumentParser
import json
from math import isfinite
from pathlib import Path
from statistics import mean

from simuler import CASES, HERE, L, MEASURES, NAMES, RULES, observations, require

MODELS = ("libre", "rugueux", "acier")


def front(index):
    """Distance en m du front réfléchi du témoin idéal depuis la lèvre."""
    t = 1.728 * index / 120
    require(1 <= t <= 1.728, "Instant de réflexion hors fenêtre")
    return L * (6*t**(2/3) - 5*t)


def score(errors):
    require(errors and all(isfinite(e) for e in errors.values()), "Série vide ou non finie")
    who, index = max(errors, key=lambda pair: abs(errors[pair]))
    return dict(count=len(errors), mae_bar=round(mean(map(abs, errors.values())), 6),
                bias_bar=round(mean(errors.values()), 6),
                peak_bar=round(errors[who, index], 6), peak_sensor=who, peak_index=index)


def compare(first, second):
    require(first.keys() == second.keys(), "Couples différents")
    change = [abs(second[k]) - abs(first[k]) for k in first]
    return dict(improved=sum(x < -1e-9 for x in change),
                worsened=sum(x > 1e-9 for x in change), count=len(change))


def predictions(rows):
    require(len(rows) == 16 and all(len(row) == 51 for row in rows), "Grille capteur-temps")
    return {(name, i): value for name, row in zip(NAMES, rows, strict=True)
            for i, value in enumerate(row, 70)}


def analyze(raw):
    channels = observations()
    expected = [tuple(item[k] for k in ("cells", "model", "layers")) for item in raw["cases"]]
    require(expected == CASES, "Variantes incomplètes ou désordonnées")
    shifts = ("-1000", "0", "1000")
    measured = {s: predictions([row["drops_bar"][s] for row in channels.values()]) for s in shifts}
    after = {k for k in measured["0"] if channels[k[0]]["distance_m"] >= front(k[1])}
    require(len(after) == 189, "Classement du retour idéal")
    cli = json.loads((HERE.parent/"mesures/resultats.json").read_bytes())["0"]["by_sensor"]
    for name in NAMES:
        require(sum(k[0] == name for k in after) == cli[name]["after"]["count"], "Dates du témoin CLI")

    def groups(series):
        return dict(total=series, after={k: series[k] for k in series if k in after})

    cases, profiles, refined = [], {}, {}
    for case, item in zip(CASES, raw["cases"], strict=True):
        n, model, layers = case
        pred = profiles[case] = predictions(item["drops_bar"])
        current = {k: v for k, v in item.items() if k != "drops_bar"}
        current["metrics"] = {}
        for shift in shifts:
            if shift != "0" and (n < 2048 or layers in (8, 16)):
                continue
            errors = {k: pred[k] - obs for k, obs in measured[shift].items()}
            current["metrics"][shift] = {key: score(s) for key, s in groups(errors).items()}
            if n == 2048 and layers in (0, 32) and shift == "0":
                refined[model] = groups(errors)
                current["by_sensor"] = {
                    name: {key: score({k: x for k, x in s.items() if k[0] == name})
                           for key, s in refined[model].items()} for name in NAMES}
        cases.append(current)

    convergence = []
    for case, p in profiles.items():
        n, model, layers = case
        for coarse in ((n//2, model, layers), (n, model, layers//2)):
            if coarse == case or coarse not in profiles:
                continue
            diff = {k: x - profiles[coarse][k] for k, x in p.items()}
            convergence.append(dict(coarse=coarse, fine=case, **score(diff)))
    effects = {}
    for base, new in zip(MODELS, MODELS[1:]):
        effects[base + "_vers_" + new] = {
            key: compare(series, refined[new][key]) for key, series in refined[base].items()}
    steel = profiles[2048, "acier", 32]
    steel_drops_bar = {name: [round(steel[name, i], 9) for i in range(70, 121)] for name in NAMES}
    return dict(protocol_sha256=RULES, observations_sha256=MEASURES,
                tables_sha256=raw["tables_sha256"], comparisons=effects,
                convergence=convergence, cases=cases, steel_drops_bar=steel_drops_bar)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("simulation", type=Path)
    args = parser.parse_args()
    print(json.dumps(analyze(json.loads(args.simulation.read_bytes())), indent=2, allow_nan=False))
