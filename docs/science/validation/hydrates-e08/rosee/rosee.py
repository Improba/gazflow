"""Rosée sur eau liquide pure dans CH4 humide. Étude hors du produit."""

from math import isfinite, log
from itertools import pairwise

import CoolProp as cp

# mg d'eau par m³ idéal de méthane sec, à 273,15 K et 101 325 Pa.
SCALE = 18015.3 * 101325 / (8.31446261815324 * 273.15)
MIN_T, MAX_T = 273.49, 340.0


def require(ok, label):
    if not ok:
        raise ValueError(label)


def positive(x):
    return type(x) in (float, int) and isfinite(x) and x > 0


def content(y):
    require(positive(y) and y < 1, "fraction molaire d'eau")
    return SCALE * y / (1 - y)


def fraction(mg_per_m3):
    require(positive(mg_per_m3), "teneur en eau")
    return mg_per_m3 / (SCALE + mg_per_m3)


class LiquidDew:
    def __init__(self):
        require(cp.__version__ == "8.1.0", "version de CoolProp")
        self.vapor = cp.AbstractState("HEOS", "Methane&Water")
        self.water = cp.AbstractState("HEOS", "Water")
        self.vapor.specify_phase(cp.iphase_gas)
        self.water.specify_phase(cp.iphase_liquid)

    def temperature(self, pa_abs, mg_per_m3):
        """Racine en K, ou None si non encadrée. Branches de phase imposées."""
        require(positive(pa_abs) and 4e6 <= pa_abs <= 23e6, "pression absolue")
        y = fraction(mg_per_m3)
        require(1e-4 <= y <= 0.005, "humidité hors domaine")
        self.vapor.set_mole_fractions([1 - y, y])

        def residual(t):
            for state in (self.vapor, self.water):
                state.update(cp.PT_INPUTS, pa_abs, t)
                require(state.first_partial_deriv(cp.iP, cp.iDmolar, cp.iT) > 0,
                        "compressibilité non physique")
            value = log(self.vapor.fugacity(1) / self.water.fugacity(0))
            require(isfinite(value), "fugacité non finie")
            return value

        a, b = MIN_T, MAX_T
        grid = [residual(a + i * (b - a) / 16) for i in range(17)]
        require(all(x > z for x, z in pairwise(grid)), "monotonie non vérifiée")
        if grid[0] < 0 or grid[-1] > 0:
            return None
        for _ in range(34):
            t = (a + b) / 2
            if residual(t) > 0:
                a = t
            else:
                b = t
        t = (a + b) / 2
        require(abs(residual(t)) < 1e-8, "résidu de fugacité")
        return t
