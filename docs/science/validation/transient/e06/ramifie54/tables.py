"""Construit les données HEOS, les témoins indépendants et les états de contrôle."""
from pathlib import Path
import sys
import hashlib

import CoolProp as cp
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"detente"/"paroi_reelle"))
from lois import coefficients, raw, require, LIMITS

P0 = 5_130_000.
T0 = 283.15
GASES = {"Methane": (2., 42., 535000., 740000.), "Nitrogen": LIMITS}


def check(gas, r, e):
    gas.update(cp.DmassUmass_INPUTS, r, e)
    require(gas.phase() in (cp.iphase_gas, cp.iphase_supercritical_gas, cp.iphase_supercritical)
            and abs(gas.umass()-e) < 1e-4 and abs(gas.rhomass()-r) < 1e-7, "état de table")
    if gas.T() < gas.T_critical():
        vapor = cp.AbstractState("HEOS", "Methane")
        vapor.update(cp.QT_INPUTS, 1., gas.T())
        require(r < .90*vapor.rhomass(), "proximité de saturation")


def props(gas, r, e):
    check(gas, r, e)
    return gas.T(), gas.viscosity(), gas.cpmass(), gas.Prandtl()


def sonic(gas):
    """Quadrature directe de dv = dp / (rho c), indépendante du solveur en log(rho)."""
    gas.update(cp.PT_INPUTS, P0, T0)
    entropy = gas.smass()
    x, w = np.polynomial.legendre.leggauss(32)
    lo, hi = P0/5, P0
    for _ in range(40):
        p = .5*(lo+hi)
        total = 0.
        for u, weight in zip(x, w):
            gas.update(cp.PSmass_INPUTS, p + .5*(P0-p)*(u+1), entropy)
            total += weight / (gas.rhomass()*gas.speed_sound())
        gas.update(cp.PSmass_INPUTS, p, entropy)
        if .5*(P0-p)*total > gas.speed_sound():
            lo = p
        else:
            hi = p
    require(abs(.5*(P0-p)*total-gas.speed_sound()) < 1.e-6, "racine sonique")
    return p, gas.rhomass()*gas.speed_sound()


def generate(name, n=64):
    require(cp.__version__ == "8.1.0", "version de CoolProp")
    gas = cp.AbstractState("HEOS", name)
    gas.update(cp.PT_INPUTS, P0, T0)
    rest = raw(gas.rhomass(), gas.umass(), gas.speed_sound(), *sonic(gas))
    bounds = GASES[name]
    r = np.linspace(*bounds[:2], n+1)
    e = np.linspace(*bounds[2:], 2*n+1)
    coef = coefficients(gas, r, e, check_state=check)
    material = raw(n, 2*n, *bounds) + coef.tobytes()
    transport = np.array([props(gas, a, b) for a in r for b in e]).tobytes()
    samples = []
    for a in (r[:-1]+r[1:])/2:
        for b in (e[:-1]+e[1:])/2:
            tr = props(gas, a, b)
            samples.append([a, b, gas.p(), gas.speed_sound(), *tr])
    blob = rest + material + transport + np.array(samples).tobytes()
    require(np.isfinite(np.frombuffer(blob, dtype=float)).all(), "données non finies")
    return blob


if __name__ == "__main__":
    for name in GASES:
        blob = generate(name)
        (Path(sys.argv[1])/f"{name}.bin").write_bytes(blob)
        print(name, hashlib.sha256(blob).hexdigest())
