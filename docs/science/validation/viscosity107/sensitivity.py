"""Isolate viscosity sensitivity at fixed mass flow, density and diameter."""
from json import loads
from math import log10
from pathlib import Path


def factor(re, relative_roughness):
    # Independent bisection of Colebrook's equation for x = 1/sqrt(f).
    def residual(x):
        return x + 2 * log10(relative_roughness / 3.7 + 2.51 * x / re)

    lo, hi = 1., 30.
    if not (re >= 4000 and residual(lo) < 0 < residual(hi)):
        raise ValueError("outside the turbulent control")
    for _ in range(60):
        x = (lo + hi) / 2
        if residual(x) < 0:
            lo = x
        else:
            hi = x
    return ((hi + lo) / 2) ** -2


def relative_error(row, re, roughness):
    ratio = row["viscosity_u_pa_s"] / row["predicted_u_pa_s"]
    return 100 * (factor(re * ratio, roughness) / factor(re, roughness) - 1)


if __name__ == "__main__":
    for cohort in loads(Path(__file__).with_name("results.json").read_text())["cohorts"]:
        for re in (1e5, 1e6):
            for roughness in (0., 1e-4, 1e-3):
                errors = [relative_error(row, re, roughness) for row in cohort["rows"]]
                print(cohort["source_table"], re, roughness, min(errors), max(errors))
