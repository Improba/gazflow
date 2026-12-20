"""Étude du relais à durée décroissante en gaz parfait, sans frottement."""
import json
from math import ceil, sqrt

import numpy as np

import amorce
from amorce import eu, lois
from initial import STAR


def simulate(exe, n, widths):
    times, _, balance, stages = amorce.solve(
        exe, lois.table("ideal", lois.FINE), lois.initial("ideal", eu.P0), [2.],
        n, 0., widths=widths)
    start = balance["start_step"]
    if times[start] >= .010:
        raise ValueError("amorce au-delà de la comparaison commune")
    accepted = np.r_[stages[:, 0], balance["final_exit_pa"]]
    ps = eu.P0 * STAR
    diffs = np.abs(accepted - ps)
    return {
        "cells": n, "widths": widths, "start_step": start, "steps": balance["steps"],
        "start_ms": times[start] * 1000.,
        "max_accepted_pa": max(diffs[start:]),
        "max_predictor_pa": max(abs(stages[start:, 1] - ps)),
        "max_late_pa": max(diffs[times >= .010]),
        "relative_residuals": {key: abs(value / balance["boundary"][key])
                               for key, value in balance["residual"].items()},
    }


def run():
    out = {}
    with amorce.executable() as exe:
        for name, law in (("uniform", lambda n: 0), ("fixed", lambda n: 32),
                          ("growing", lambda n: ceil(sqrt(n)))):
            out[name] = [simulate(exe, n, law(n)) for n in (256, 512, 1024, 2048)]
    if out["fixed"][2] != out["growing"][2]:
        raise ValueError("divergence à 1 024 cellules")
    return out


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, allow_nan=False))
