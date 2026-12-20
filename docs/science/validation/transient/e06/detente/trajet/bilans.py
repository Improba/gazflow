"""Bilans spatiaux et flux de bord du premier trajet, sans solveur de réseau."""

import json
from math import fsum, isfinite, pi, sqrt
from pathlib import Path
import sys

import CoolProp as cp

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from gaz_reel import read, require


def isentrope(law, p0, par):
    """Retourne (rho, c, énergie interne massique, enthalpie massique) en SI."""
    t0 = par["temperature_k"]
    if law == "ideal":
        gamma = par["gamma"]
        rho0 = p0 / (par["r_j_kg_k"] * t0)

        def state(p):
            rho = rho0 * (p / p0)**(1 / gamma)
            e = p / (rho * (gamma - 1))
            return rho, sqrt(gamma * p / rho), e, gamma * e
    else:
        gas = cp.AbstractState(law, "Nitrogen")
        gas.update(cp.PT_INPUTS, p0, t0)
        entropy = gas.smass()

        def state(p):
            gas.update(cp.PSmass_INPUTS, p, entropy)
            require(gas.T() > gas.T_critical() and abs(gas.smass() - entropy) < 1e-4,
                    "isentrope hors domaine")
            return gas.rhomass(), gas.speed_sound(), gas.umass(), gas.hmass()
    return state


def balances(model, par, n):
    """Au contact avec le fond, x = t (c - u). Les vitesses u sont sortantes."""
    p0, pe = model["initial_pa"], model["critical_pa"]
    require(isinstance(n, int) and n > 0 and 0 < par["back_pa"] < pe < p0,
            "sortie sonique ou maillage incompatible")
    state = isentrope(model["law"], p0, par)
    area = pi * (par["diameter_m"] / 2)**2
    rho0, c0, e0, _ = state(p0)
    duration = par["length_m"] / c0
    mass0 = area * par["length_m"] * rho0
    dp = (p0 - pe) / n
    rho, c, u, ray = rho0, c0, 0.0, c0
    densities = [rho0, 0.0, rho0 * e0, 0.0]
    integrals = [[], [], [], []]
    for i in range(1, n + 1):
        p = p0 - i * dp
        rm, cm, _, _ = state(p + dp / 2)
        r, a, e, h = state(p)
        require(min(rm, cm, r, a) > 0 and all(map(isfinite, (rm, cm, r, a, e, h))),
                "état non physique")
        u += dp / 6 * (1 / (rho * c) + 4 / (rm * cm) + 1 / (r * a))
        next_ray = a - u
        if i == n:
            sonic_error = next_ray
            require(abs(sonic_error) < 1e-5, "vitesse au débouché")
            next_ray = 0.0
        require(0 <= next_ray < ray, "rayons incompatibles")
        volume = area * duration * (ray - next_ray)
        new = [r, r * u, r * e, r * u**2 / 2]
        for terms, left, right in zip(integrals, densities, new, strict=True):
            terms.append(volume * (left + right) / 2)
        rho, c, ray, densities = r, a, next_ray, new
    mass, momentum, internal, kinetic = map(fsum, integrals)
    # Condition de frontière prescrite u_e = c_e, indépendante de l'intégrale de u.
    discharge = area * rho * c
    released = duration * discharge
    impulse = duration * (area * (p0 - pe) - discharge * c)
    work = released * pe / rho
    energy_out = released * (h + c**2 / 2)
    return dict(
        panels=n, duration_s=duration, sonic_error_m_s=sonic_error,
        initial_mass_kg=mass0, final_mass_kg=mass,
        final_momentum_kg_m_s=momentum, initial_energy_j=mass0 * e0,
        final_internal_j=internal, final_kinetic_j=kinetic,
        discharge_kg_s=discharge, released_kg=released,
        impulse_n_s=impulse, pressure_work_j=work, released_j=energy_out,
        residual_kg=mass - mass0 + released, residual_kg_m_s=momentum - impulse,
        residual_j=internal + kinetic - mass0 * e0 + energy_out,
    )


def calculate():
    require(cp.__version__ == "8.1.0", "version de CoolProp")
    par = read("reference.json",
               "3a7773ac9c8f5c6551ffe33800201842386dd8a50dad7ecd44576ad51efb41a8")["inputs"]
    cases = read("gaz_reel.json",
                 "0cea234b0a6eec1d0413290a3b2d569e948e0b4c17b4c48faf2dc7e8458ba66a")
    return [dict(law=m["law"], initial_pa=m["initial_pa"], critical_pa=m["critical_pa"],
                 grids=[balances(m, par, n) for n in (256, 512, 1024)])
            for m in cases["results"]]


if __name__ == "__main__":
    print(json.dumps(calculate(), allow_nan=False, indent=2))
