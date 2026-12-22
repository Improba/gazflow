"""Pression p(rho,e) interpolée et contrôles directs des propriétés de N₂."""

from contextlib import contextmanager
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import CoolProp as cp
import numpy as np


HERE = Path(__file__).resolve().parent
LIMITS = 2., 70., 110000., 245000.  # kg/m³, J/kg
FINE = 64
COARSE = 32


def require(value, message):
    if not value:
        raise ValueError(message)


@contextmanager
def executable():
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "tube"
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror",
                        "-O3", "-ffp-contract=off", str(HERE / "tube.cpp"), "-o", str(path)],
                       check=True, env=dict(os.environ, TMPDIR=tmp))
        yield path


def raw(*items):
    return np.asarray(items, dtype=np.float64).tobytes()


def call(exe, mode, table, args):
    run = subprocess.run([exe, mode], input=table + args, capture_output=True)
    require(run.returncode == 0, run.stderr.decode())
    output = np.frombuffer(run.stdout, dtype=np.float64)
    require(np.isfinite(output).all(), "résultat non fini")
    return output


def initial(law, p0):
    if law == "ideal":
        rt = 283.15 * 8.31446261815324 / 0.0280134
        return p0 / rt, rt / .4
    gas = cp.AbstractState(law, "Nitrogen")
    gas.update(cp.PT_INPUTS, p0, 283.15)
    return gas.rhomass(), gas.umass()


def update(gas, r, e):
    gas.update(cp.DmassUmass_INPUTS, r, e)
    require(gas.T() > gas.T_critical() and abs(gas.umass() - e) < 1e-4 and
            abs(gas.rhomass() - r) < 1e-7, "état de table incohérent")


def coefficients(gas, r, e, *, check_state=update):
    """16 coefficients par rectangle, en coordonnées réduites à [0,1]²."""
    dr, de = r[1]-r[0], e[1]-e[0]
    p, x, y, xy = np.empty((4, len(r), len(e)))
    for i, density in enumerate(r):
        for j, energy in enumerate(e):
            check_state(gas, density, energy)
            p[i, j] = gas.p()
            x[i, j] = dr * gas.first_partial_deriv(cp.iP, cp.iDmass, cp.iUmass)
            y[i, j] = de * gas.first_partial_deriv(cp.iP, cp.iUmass, cp.iDmass)
            xy[i, j] = dr * de * gas.second_partial_deriv(
                cp.iP, cp.iDmass, cp.iUmass, cp.iUmass, cp.iDmass)
    hermite = np.array([[1., 0, 0, 0], [0, 0, 1, 0], [-3, 3, -2, -1], [2, -2, 1, 1]])
    nodes = np.empty((len(r)-1, len(e)-1, 4, 4))
    for a, b, values in ((0, 0, p), (2, 0, x), (0, 2, y), (2, 2, xy)):
        for i in range(2):
            for j in range(2):
                nodes[:, :, a+i, b+j] = values[i:i+len(r)-1, j:j+len(e)-1]
    return hermite @ nodes @ hermite.T


def table(law, size):
    if law == "ideal":
        return raw(0, 0, *LIMITS)
    gas = cp.AbstractState(law, "Nitrogen")
    r = np.linspace(*LIMITS[:2], size+1)
    e = np.linspace(*LIMITS[2:], 2*size+1)
    coef = coefficients(gas, r, e)
    require(np.isfinite(coef).all(), "coefficients non finis")
    return raw(size, 2*size, *LIMITS) + coef.tobytes()


def evaluate(exe, tab, points):
    inputs = np.asarray(points, dtype=np.float64)
    require(inputs.shape == (len(points), 2), "couples (ρ,e) attendus")
    values = call(exe, "thermo", tab, raw(len(points)) + inputs.tobytes())
    return values.reshape(len(points), 2)


def accuracy(exe, law, size, tab):
    gas = cp.AbstractState(law, "Nitrogen")
    r = np.linspace(*LIMITS[:2], size+1)
    e = np.linspace(*LIMITS[2:], 2*size+1)
    points = [(a+fr*(r[1]-r[0]), b+fe*(e[1]-e[0]))
              for fr, fe in ((.5, .5), (.2, .8)) for a in r[:-1] for b in e[:-1]]
    direct = []
    for density, energy in points:
        update(gas, density, energy)
        direct.append([gas.p(), gas.speed_sound()])
    values = evaluate(exe, tab, points)
    err = np.abs(values / direct - 1).max(axis=0)
    if size == FINE:
        require(err.max() < 1e-5, f"écart de table {law} {err}")
    return dict(law=law, intervals=[size, 2*size], samples=len(points),
                max_relative_pressure=err[0], max_relative_sound=err[1])
