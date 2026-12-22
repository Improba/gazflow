"""Comparer le binaire réel aux 16 capteurs de l'essai 11, sans calage."""
import argparse
from hashlib import sha256
import json
from math import isclose, isfinite
from pathlib import Path
from statistics import mean
import subprocess

from extraire import HERE, L, HORIZON_S, NAMES

MEASURES = "d5fa46fbf492c509a5d94f2fdee137d4bd00afd7e20b9ccac69169c24589861a"
PLAN = "764c9256c61e5d1fc8330e335a941c7989e7e6963afb51f6b01b616269ad0ddc"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def model(binary, distances):
    positions = [L+x for x in distances]
    request = dict(length_m=2*L, diameter_m=0.0408, opening_m=L, pressure_pa_abs=5130000,
                   back_pressure_pa_abs=100000, temperature_k=283.15, sensors_m=positions)
    data = json.loads(subprocess.check_output([binary, "tube", "-"],
                      input=json.dumps(request).encode(), timeout=20))
    require(data["method"] == "isolated_tube_first_return/v1", "Méthode différente")
    require(len(data["samples"]) == 121 and len(data["sensors"]) == len(positions), "Série incomplète")
    require(isclose(data["horizon_s"], HORIZON_S, rel_tol=1e-12), "Fenêtre incorrecte")
    for pos, s in zip(positions, data["sensors"], strict=True):
        require(isclose(pos, s["position_m"], rel_tol=1e-12), "Positions différentes")
        travel = HORIZON_S / 1.728
        y = (s["reflection_s"]/travel)**(1/3)
        require(1 <= y <= 1.2 and abs(y*y*(6-5*y)-(pos-L)/L) < 1e-12, "Arrivée de l’écho")
    for i, sample in enumerate(data["samples"]):
        require(isclose(sample["time_s"], HORIZON_S*i/120, rel_tol=1e-12), "Grille différente")
        p = sample["pressures_pa_abs"]
        require(len(p) == len(positions) and all(0 < x <= 5130000 for x in p), "Pressions invalides")
    return data


def metrics(values):
    if not values:
        return None
    peak = max(values, key=lambda x: abs(x[2]))
    return dict(count=len(values), reflected_mae_bar=round(mean(abs(x[2]) for x in values), 6),
                simple_mae_bar=round(mean(abs(x[3]) for x in values), 6),
                improved=sum(abs(x[2])+1e-9 < abs(x[3]) for x in values),
                worsened=sum(abs(x[3])+1e-9 < abs(x[2]) for x in values),
                max_signed_bar=round(peak[2], 6), peak_sensor=peak[0], peak_index=peak[1])


def compare(binary):
    raw = (HERE / "mesures.json").read_bytes()
    require(sha256(raw).hexdigest() == MEASURES, "Mesures modifiées")
    require(sha256((HERE/"protocole.md").read_bytes()).hexdigest() == PLAN, "Protocole modifié")
    channels = json.loads(raw)["channels"]
    require(list(channels) == NAMES, "Voies incomplètes")
    predictions = {}
    speed = L * 1.728 / HORIZON_S
    for names in [NAMES[:8], NAMES[8:]]:
        data = model(binary, [channels[name]["distance_m"] for name in names])
        for j, name in enumerate(names):
            distance = channels[name]["distance_m"]
            preds = []
            for s in data["samples"][70:]:
                t = s["time_s"]
                ideal = 51.3 * (1 - ((5 + distance/(speed*t))/6)**7)
                actual = 51.3 - s["pressures_pa_abs"][j]/1e5
                reflected = t >= data["sensors"][j]["reflection_s"]
                require(reflected or abs(actual-ideal) < 1e-9, "Influence du fond trop précoce")
                preds.append((actual, ideal, reflected))
            predictions[name] = preds
    results = {}
    for shift in ("-1000", "0", "1000"):
        rows = []
        for name in NAMES:
            obs = channels[name]["drops_bar"][shift]
            for i, (drop, (full, simple, echo)) in enumerate(zip(obs, predictions[name], strict=True), 70):
                require(isfinite(drop), "Observation non finie")
                rows.append((name, i, full-drop, simple-drop, echo))
        require(len(rows) == 16*51, "Couples absents")
        results[shift] = dict(before=metrics([r for r in rows if not r[4]]),
                              after=metrics([r for r in rows if r[4]]), total=metrics(rows))
        if shift == "0":
            results[shift]["by_sensor"] = {
                k: dict(all=metrics([r for r in rows if r[0] == k]),
                        after=metrics([r for r in rows if r[0] == k and r[4]])) for k in NAMES}
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    output = compare(args.binary.resolve())
    if args.check:
        require(output == json.loads((HERE / "resultats.json").read_bytes()), "Résultats différents")
    print(json.dumps(output, indent=2, allow_nan=False))
