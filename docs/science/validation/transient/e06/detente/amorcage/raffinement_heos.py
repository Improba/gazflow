"""Contrôle du transfert à HEOS de la loi de relais choisie en gaz parfait."""
import json
from math import ceil, sqrt
from pathlib import Path

import numpy as np

import amorce
from amorce import etude, eu, lois
from campagne import Onde

HERE = Path(__file__).resolve().parent


def compute(exe, tab, n, widths, ref, positions, archive):
    t, p, b, stages = amorce.solve(exe, tab, lois.initial("HEOS", eu.P0),
                                   positions, n, 0., widths=widths)
    first = b["start_step"]
    if t[first] >= .010:
        raise ValueError("amorce trop longue")
    accepted = np.r_[stages[:, 0], b["final_exit_pa"]]
    if (n, widths) in archive:
        old = archive[n, widths]
        for key in ("min_exit_pa", "final_exit_pa"):
            if abs(old[key] - b[key]) > .01:
                raise ValueError("pression différente du contrôle initial")
    fields = {k: b["boundary"][k] - eu.END * ref.boundary[j] for j, k in enumerate(etude.UNITS)}
    row = {
        "widths": widths, "start_ms": t[first] * 1000.,
        "max_accepted_pa": max(abs(accepted[first:] - ref.sonic_p)),
        "max_predictor_pa": max(abs(stages[first:, 1] - ref.sonic_p)),
        "max_late_pa": max(abs(accepted[t >= .010] - ref.sonic_p)),
        "boundary_error": fields,
        "relative_residuals": {k: abs(v / b["boundary"][k]) for k, v in b["residual"].items()},
    }
    hits = np.array([eu.first_hits(t, p, eu.P0 - 1e5 * d) for d in etude.prev.DROPS])
    return row, hits


def grid(exe, tab, n, ref, positions, archive):
    excluded = []
    if n == 256:
        # PT216 is beyond the last centre. No extrapolation against the wall.
        last_centre = eu.L * (1 - .875 / n + .375 / n**2)
        if not positions[-2] < last_centre < positions[-1] or positions[-1] <= ref.c0 * eu.END:
            raise ValueError("géométrie de PT216 différente")
        excluded.append(etude.prev.NAMES[-1])
        positions = positions[:-1]
    modes = {"uniform": 0, "fixed": 32, "growing": ceil(sqrt(n))}
    trials = {w: compute(exe, tab, n, w, ref, positions, archive) for w in sorted(set(modes.values()))}
    exact = ref.first_passages(positions)
    valid = np.isfinite(exact)
    after = max(row["start_ms"] for row, _ in trials.values()) / 1000
    common = valid & (exact >= after)
    for _, hits in trials.values():
        common &= np.isfinite(hits) & (hits >= after)
    result = {}
    for key, w in modes.items():
        row, hits = trials[w]
        changes = [[etude.prev.DROPS[i], etude.prev.NAMES[j + 1]]
                   for i, j in np.argwhere(valid != np.isfinite(hits))]
        errors = []
        for i, d in enumerate(etude.prev.DROPS):
            values = np.abs(hits[i, common[i]] - exact[i, common[i]]) * 1e6
            if not len(values):
                raise ValueError("aucune arrivée commune")
            errors.append({"bar": d, "pairs": len(values), "mae_us": values.mean(), "max_us": max(values)})
        result[key] = dict(row, changes=changes, errors=errors)
    return dict(cells=n, excluded=excluded, modes=result)


def run():
    _, positions, _, _ = etude.inputs()
    previous = json.loads((HERE / "resultats.json").read_text())
    archive = {(r["cellules"], r["largeur_amorce"]): r["bilan"] for r in previous["trajectoires"]
               if r["loi"] == "HEOS" and not r["darcy"]}
    if len(archive) != 6:
        raise ValueError("contrôle incomplet")
    ref = Onde("HEOS", 16384, 8)
    tab = lois.table("HEOS", lois.FINE)
    with amorce.executable() as exe:
        return [grid(exe, tab, n, ref, positions[1:], archive) for n in (256, 512, 1024, 2048)]


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, allow_nan=False))
