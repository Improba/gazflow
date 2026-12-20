"""Confrontation au premier passage sur les seules données dérivées SINTEF."""

from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from statistics import mean

import numpy as np

from euler import (AREA, BACK, C0, D, END, GAMMA, GM, L, P0, RT, first_hits,
                   require, solve)


HERE = Path(__file__).resolve().parent
DATA = HERE.parent / "trajet" / "delais.json"
PROTOCOL = "ff791f8dd7954bbff91c6be2f841347c8233ef5f031c8df6892e96bda7942668"
DIGEST = "d8d6946106472c2cded104c7c57fb2a35e499bcfe379b088c808a27643cc9b4c"
NAMES = ["PT201"] + [f"PT{i}" for i in range(206, 217)]
DROPS = [2, 5, 10, 15, 20]
PRESSURES = (P0, P0 + 1e5)
GRIDS = (512, 1024, 2048)
FACTORS = (0., 0.010)


def sealed(path, digest):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == digest, f"empreinte différente pour {path.name}")
    return raw


def inputs(path):
    sealed(HERE / "protocole.md", PROTOCOL)
    data = json.loads(sealed(path, DIGEST))
    positions = np.array([data["positions_m"][name] for name in NAMES])
    require(np.all(np.diff(positions) > 0) and END < L / C0, "géométrie ou horizon")
    return data, positions


def exact(positions, p0):
    """Onde centrée sans paroi. Inversion analytique de chaque niveau."""
    k = 2 / GM
    speed = C0 * ((k + 1) * (1 - 1e5 * np.array(DROPS) / p0)**(1 / (k + 2)) - k)
    return positions[None, :] / speed[:, None]


def reference_flux():
    """Masse et énergie sorties à END pour le témoin analytique."""
    y = 2 / (GAMMA + 1)
    ps = P0 * y**(2 * GAMMA / GM)
    cs = C0 * y
    require(ps > BACK, "régime de sortie")
    mass = END * AREA * P0 / RT * y**(2 / GM) * cs
    return dict(kg=mass, j=mass * (cs**2 / GM + cs**2 / 2))


def compare(origin, target, delay_us, end_us):
    start = origin["time_us"]
    cutoff = end_us - start
    seen = target["time_us"]
    require(cutoff > 0 and delay_us > 0 and (seen is None or start < seen <= end_us),
            "délai incompatible")
    low = target["sensitivity_us"][0] - origin["sensitivity_us"][1]
    high = target["sensitivity_us"][1]
    if high is not None:
        high -= origin["sensitivity_us"][0]
    hit = delay_us <= cutoff
    if seen is None:
        kind = "observation_censored" if hit else "both_censored"
    else:
        kind = "paired" if hit else "model_censored"
    capped = min(delay_us, cutoff)
    return dict(kind=kind, capped_us=capped, early=bool(hit and delay_us < low),
                late=bool(high is not None and capped > high),
                error_us=capped - (cutoff if seen is None else seen - start))


def score(data, hits):
    end = data["source"]["window_us"][1]
    obs = data["observations"]
    rows = []
    for i, drop in enumerate(DROPS):
        origin = obs[NAMES[0]]["levels"][i]
        require(origin["drop_bar"] == drop and
                hits[i, 0] + (end - origin["time_us"]) * 1e-6 <= END, "durée insuffisante")
        for j, name in enumerate(NAMES[1:], 1):
            target = obs[name]["levels"][i]
            require(target["drop_bar"] == drop, "niveau")
            delay = 1e6 * float(hits[i, j] - hits[i, 0])
            rows.append(compare(origin, target, delay, end))
    return rows


def summary(rows):
    paired = [r["error_us"] for r in rows if r["kind"] == "paired"]
    return dict(counts=dict(Counter(r["kind"] for r in rows)),
                clipped_mae_us=mean(abs(r["error_us"]) for r in rows),
                paired_mae_us=mean(map(abs, paired)) if paired else None,
                paired_bias_us=mean(paired) if paired else None,
                before_lower=sum(r["early"] for r in rows),
                after_upper=sum(r["late"] for r in rows))


def differences(rows, baseline):
    changes = [abs(r["capped_us"] - b["capped_us"])
               for r, b in zip(rows, baseline, strict=True)]
    return dict(max_us=max(changes), mean_us=mean(changes),
                changed=sum(r["kind"] != b["kind"] for r, b in zip(rows, baseline)))


def peak_drop(data, times, pressure, p0, t201):
    """Maximum de la baisse de pression à PT212 avant censure des 20 bar."""
    cutoff = t201 + (data["source"]["window_us"][1]
                     - data["observations"]["PT201"]["levels"][-1]["time_us"]) * 1e-6
    pt = pressure[:, NAMES.index("PT212")]
    floor = min(pt[times <= cutoff].min(), np.interp(cutoff, times, pt))
    return float((1 - floor / P0) * p0 / 1e5)


def clean(obj):
    if isinstance(obj, dict):
        return {key: clean(value) for key, value in obj.items()}
    if isinstance(obj, list):
        return [clean(value) for value in obj]
    if isinstance(obj, float):
        return float(f"{obj:.10g}")
    return obj


def study(path):
    data, positions = inputs(path)
    cases = []
    for darcy in FACTORS:
        previous = {}
        for n in GRIDS:
            times, pressure, balance = solve(n, darcy, positions)
            case = dict(darcy=darcy, cells=n, balance_5130000_pa=balance, results=[])
            for p0 in PRESSURES:
                hits = np.array([first_hits(times, pressure, P0 * (1 - drop * 1e5 / p0))
                                 for drop in DROPS])
                rows = score(data, hits)
                result = dict(initial_pa=p0, **summary(rows),
                              pt201_us=(1e6 * hits[:, 0]).tolist(),
                              pt212_max_drop_bar=peak_drop(data, times, pressure, p0, hits[-1, 0]))
                if darcy == 0:
                    analytical = score(data, exact(positions, p0))
                    result["vs_exact"] = differences(rows, analytical)
                if p0 in previous:
                    result["vs_previous"] = differences(rows, previous[p0])
                previous[p0] = rows
                if n == GRIDS[-1]:
                    result["levels"] = []
                    for i, drop in enumerate(DROPS):
                        level = rows[i * 11:(i + 1) * 11]
                        delays = [None if r["kind"] in ("both_censored", "model_censored")
                                  else r["capped_us"] for r in level]
                        result["levels"].append(dict(drop_bar=drop, delays_us=delays,
                                                     **summary(level)))
                case["results"].append(result)
            cases.append(case)
    return clean(dict(protocol_sha256=PROTOCOL, delais_sha256=DIGEST, targets=NAMES[1:],
                      time_s=END, exact_released_5130000_pa=reference_flux(), cases=cases))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--delais", type=Path, default=DATA)
    with np.errstate(over="raise", divide="raise", invalid="raise"):
        print(json.dumps(study(parser.parse_args().delais), indent=2, allow_nan=False))
