"""Comparaison de deux lois de gaz réel, valeurs et décomptes sur les mêmes délais."""

import json
import os
from pathlib import Path
import sys

import CoolProp as cp
import numpy as np

from lois import HERE, COARSE, FINE, accuracy, call, executable, initial, raw, require, table


ROOT = Path(os.environ.get("DETENTE", HERE.parent))
sys.path.insert(0, str(ROOT / "paroi"))
import euler as eu
import paroi as prev


PROTOCOL = "a6a17064adc973fcca1efa29c2e34ef413469c81ed02feb781708488df03a7b4"
SEALS = {
    "gaz_reel.json": "0cea234b0a6eec1d0413290a3b2d569e948e0b4c17b4c48faf2dc7e8458ba66a",
    "trajet/bilans.json": "343d849934cf9a1c821f4e9d780e44d76cd6164524c784daa4fa10e3846637d8",
    "trajet/delais.json": prev.DIGEST,
    "paroi/resultats.json": "96e920400774bc025c856082ee5fa7a37fe9936253e2f1ac985ed0c621496f26",
    "paroi/euler.py": "ca4ab6b0f8fac01fcffc5c6df1a17b20e1a1fb6dc61041450a4d9ed15eb22b27",
    "paroi/paroi.py": "c49c6805d99b0a007b5f8a82d55f83f98e5a7632967e09fe742a7f2de9170bd1",
}
LAWS = ("PR", "HEOS")
UNITS = ("kg", "kg_m_s", "j")


def inputs():
    prev.sealed(HERE / "protocole.md", PROTOCOL)
    docs = {name: prev.sealed(ROOT / name, digest) for name, digest in SEALS.items()}
    data, positions = prev.inputs(ROOT / "trajet/delais.json")
    ref = {}
    for model, flows in zip(json.loads(docs["gaz_reel.json"])["results"],
                            json.loads(docs["trajet/bilans.json"]), strict=True):
        require(all(model[key] == flows[key] for key in ("law", "initial_pa", "critical_pa")),
                "références différentes")
        require([x["drop_bar"] for x in model["rows"]] == prev.DROPS and
                model["head_m_s"] * eu.END < eu.L, "niveaux ou horizon")
        speeds = np.array([x["speed_m_s"] for x in model["rows"]])
        hits = positions[None, :] / speeds[:, None]
        flux = flows["grids"][-1]
        scale = eu.END / flux["duration_s"]
        exported = np.array([flux["released_kg"], flux["impulse_n_s"], flux["released_j"]])
        ref[model["law"], model["initial_pa"]] = dict(
            critical_pa=model["critical_pa"], rows=prev.score(data, hits),
            boundary=-scale * exported)
    return data, positions, ref, json.loads(docs["paroi/resultats.json"])


def fields(values):
    return dict(zip(UNITS, values.tolist(), strict=True))


def solve(exe, tab, rest, positions, cells, factor, end=eu.END):
    args = raw(cells, factor, eu.L, eu.D, end, eu.CFL, *rest, len(positions), *positions)
    out = call(exe, "tube", tab, args)
    steps = int(out[0])
    times = np.linspace(0, end, steps+1)
    pressure = out[1:-14].reshape(steps+1, len(positions))
    first, last, boundary, wall = eu.AREA * out[-12:].reshape(4, 3)
    residual = last - first - boundary - wall
    require(np.all(np.abs(residual) < 1e-10 * np.abs(boundary)), "défaut de bilan")
    balance = dict(steps=steps, max_cfl=out[-14], min_exit_pa=out[-13], initial=fields(first),
                   final=fields(last), boundary=fields(boundary), wall=fields(wall),
                   residual=fields(residual))
    return times, pressure, balance


def archived_rows(data, levels):
    rows = []
    end = data["source"]["window_us"][1]
    obs = data["observations"]
    for i, (level, drop) in enumerate(zip(levels, prev.DROPS, strict=True)):
        require(level["drop_bar"] == drop, "niveau")
        for name, delay in zip(prev.NAMES[1:], level["delays_us"], strict=True):
            rows.append(prev.compare(obs["PT201"]["levels"][i], obs[name]["levels"][i],
                                     delay if delay is not None else np.inf, end))
    return rows


def simulate(exe, tab, data, positions, law, p0, n, factor, ref):
    rest = initial(law, p0)
    t, p, balance = solve(exe, tab, rest, positions, n, factor)
    require(abs(p[0, 0]/p0 - 1) < 1e-5, "pression initiale")
    hits = np.array([eu.first_hits(t, p, p0-1e5*drop) for drop in prev.DROPS])
    rows = prev.score(data, hits)
    stop = hits[-1, 0] + (data["source"]["window_us"][1] -
                          data["observations"]["PT201"]["levels"][-1]["time_us"]) * 1e-6
    pt = p[:, prev.NAMES.index("PT212")]
    floor = min(pt[t <= stop].min(), np.interp(stop, t, pt))
    case = dict(law=law, initial_pa=p0, cells=n, darcy=factor, balance=balance,
                pt201_us=(1e6*hits[:, 0]).tolist(), pt212_max_drop_bar=(p0-floor)/1e5,
                **prev.summary(rows))
    if not factor:
        exact = ref[law, p0]
        case["vs_exact"] = prev.differences(rows, exact["rows"])
        boundary = np.array([balance["boundary"][unit] for unit in UNITS])
        case["boundary_minus_exact"] = fields(boundary - exact["boundary"])
    if n == prev.GRIDS[-1]:
        levels = []
        for i, drop in enumerate(prev.DROPS):
            subset = rows[11*i:11*(i+1)]
            values = [None if row["kind"] in ("both_censored", "model_censored")
                      else row["capped_us"] for row in subset]
            levels.append(dict(drop_bar=drop, delays_us=values, **prev.summary(subset)))
        case["levels"] = levels
    return case, rows


def controlled_comparison(before, after):
    paired = all(r["counts"]["paired"] == 42 for r in (before, after))
    both = all(after[key] < before[key] for key in ("clipped_mae_us", "paired_mae_us"))
    small = [after["levels"][i]["paired_mae_us"] <= before["levels"][i]["paired_mae_us"]
             for i in (0, 1)]
    return dict(law=before["law"], initial_pa=before["initial_pa"], paired_42=paired,
                both_means_lower=both, no_increase_2_bar=small[0], no_increase_5_bar=small[1],
                joint_criterion=paired and both and all(small))


def study(exe):
    require(cp.__version__ == "8.1.0", "version de CoolProp")
    data, positions, ref, ideal = inputs()
    tables, sonic, cases, criteria = [], [], [], []
    for law in LAWS + ("ideal",):
        fine = table(law, FINE)
        if law != "ideal":
            coarse = table(law, COARSE)
            tables.extend([accuracy(exe, law, size, tab)
                           for size, tab in ((COARSE, coarse), (FINE, fine))])
        for p0 in (prev.PRESSURES if law != "ideal" else (eu.P0,)):
            r, e = initial(law, p0)
            z = call(exe, "sonic", fine, raw(r, 0, e))
            error = z[-1] - ref[law, p0]["critical_pa"]
            require(abs(error) < 1., "écart à la pression sonique de référence")
            sonic.append(dict(law=law, initial_pa=p0, critical_pa=z[-1], error_pa=error))
            pair = []
            for factor in prev.FACTORS:
                last = None
                for n in (prev.GRIDS if law != "ideal" else prev.GRIDS[-1:]):
                    print(law, p0, factor, n, file=sys.stderr, flush=True)
                    args = data, positions, law, p0, n, factor, ref
                    case, rows = simulate(exe, fine, *args)
                    if last is not None:
                        case["vs_previous"] = prev.differences(rows, last)
                    if n == prev.GRIDS[0]:
                        other, base = simulate(exe, coarse, *args)
                        case["vs_coarse_table"] = prev.differences(rows, base)
                        case["coarse_balance"] = other["balance"]
                    if law == "ideal":
                        old = next(c["results"][0] for c in ideal["cases"]
                                   if c["cells"] == n and c["darcy"] == factor)
                        case["vs_ideal_pressure_reconstruction"] = prev.differences(
                            rows, archived_rows(data, old["levels"]))
                    last = rows
                    cases.append(case)
                pair.append(case)
            if law != "ideal":
                criteria.append(controlled_comparison(*pair))
    return prev.clean(dict(protocol_sha256=PROTOCOL, sources=SEALS, coolprop=cp.__version__,
                           time_s=eu.END, targets=prev.NAMES[1:], tables=tables, sonic=sonic,
                           comparisons=criteria, cases=cases))


if __name__ == "__main__":
    with executable() as program, np.errstate(over="raise", divide="raise", invalid="raise"):
        print(json.dumps(study(program), indent=2, allow_nan=False))
