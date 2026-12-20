"""Détente adiabatique N₂. SI, x et vitesse v positifs de la sortie vers le fond."""

from math import ceil, pi, sqrt

import numpy as np


L, D = 61.654, 0.0408
AREA = pi * D**2 / 4
GAMMA = 1.4
GM = GAMMA - 1
RT = 283.15 * 8.31446261815324 / 0.0280134
C0 = sqrt(GAMMA * RT)
P0, BACK = 5.13e6, 1e5
END = 0.171
CFL = 0.45


def require(condition, message):
    if not condition:
        raise ValueError(message)


def primitive(state):
    rho, m, energy = state
    require(rho.min() > 0, "masse volumique")
    v = m / rho
    p = GM * (energy - 0.5 * m * v)
    require(p.min() > 0 and np.isfinite(p.max()), "pression")
    return np.array([rho, v, p])


def outlet(rho, v, p):
    """Détente isentropique locale vers le rayon sonique, v* = −c*."""
    c = sqrt(GAMMA * p / rho)
    require(abs(v) < c, "cellule de sortie non subsonique")
    sonic = (2 * c - GM * v) / (GAMMA + 1)
    ps = p * (sonic / c)**(2 * GAMMA / GM)
    require(ps > BACK, "contre-pression incompatible avec la sortie sonique")
    return GAMMA * ps / sonic**2, -sonic, ps


def state_flux(rho, v, p):
    m = rho * v
    energy = p / GM + 0.5 * m * v
    return (np.array([rho, m, energy]),
            np.array([m, m * v + p, (energy + p) * v]))


def speed(rho, v, p):
    require(rho.min() > 0 and p.min() > 0, "reconstruction invalide")
    return np.abs(v) + np.sqrt(GAMMA * p / rho)


def faces(w, dx, distance):
    """Reconstruction linéaire par minmod des deux pentes voisines."""
    gradient = np.diff(w) / distance
    a, b = gradient[:, :-1], gradient[:, 1:]
    change = np.zeros_like(w)
    change[:, 1:-1] = (0.25 * dx[1:-1] * (np.sign(a) + np.sign(b))
                       * np.minimum(np.abs(a), np.abs(b)))
    return (w + change)[:, :-1], (w - change)[:, 1:]


def fluxes(state, dx, distance):
    w = primitive(state)
    left, right = faces(w, dx, distance)
    wave = np.maximum(speed(*left), speed(*right))
    ul, fl = state_flux(*left)
    ur, fr = state_flux(*right)
    flux = np.empty_like(state, shape=(3, len(dx) + 1))
    flux[:, 1:-1] = 0.5 * (fl + fr - wave * (ur - ul))
    exit_state = outlet(*w[:, 0])
    flux[:, 0] = state_flux(*exit_state)[1]
    # Flux de Rusanov contre l’image de la dernière cellule, vitesse opposée.
    rho, v, p = w[:, -1]
    wall_speed = abs(v) + sqrt(GAMMA * p / rho)
    flux[:, -1] = 0, p + rho * v * (v + wall_speed), 0
    return flux, max(wave.max(), -2 * exit_state[1], wall_speed), exit_state[2]


def brake(state, dx, duration, darcy):
    """Freinage exact à densité et énergie fixes. Retourne l’impulsion par unité d’aire."""
    if darcy == 0:
        return 0.
    require(0 < darcy and np.isfinite(darcy), "facteur de Darcy")
    m = state[1]
    ratio = darcy * duration / (2 * D) * np.abs(m / state[0])
    m /= 1 + ratio
    return -np.sum(dx * ratio * m)


def first_hits(times, pressure, threshold):
    """Dates en secondes pour un niveau, une valeur par capteur. Infini si hors fenêtre."""
    require(np.all(pressure[0] > threshold), "passage initial")
    below = pressure <= threshold
    indices = below.argmax(axis=0)
    hits = np.full(pressure.shape[1], np.inf)
    cols = np.flatnonzero(indices)
    steps = indices[cols]
    high, low = pressure[steps - 1, cols], pressure[steps, cols]
    weight = (high - threshold) / (high - low)
    hits[cols] = times[steps - 1] + weight * (times[steps] - times[steps - 1])
    return hits


def solve(n, darcy, positions):
    """Pas fixe, borne de vitesse 2c₀ contrôlée à chaque étage, sortie à gauche."""
    s = np.linspace(0, 1, n + 1)
    edges = L * (s / 4 + 0.75 * s**2)
    dx = np.diff(edges)
    centers = edges[:-1] + dx / 2
    distance = np.diff(centers)
    require(np.all((positions >= centers[0]) & (positions <= centers[-1])), "capteur")
    steps = ceil(END * 2 * C0 / (CFL * dx.min()))
    dt = END / steps
    times = np.linspace(0, END, steps + 1)
    pressure = np.empty((steps + 1, len(positions)))
    pressure[0] = P0
    state = np.empty((3, n))
    state[:] = np.array([P0 / RT, 0., P0 / GM])[:, None]
    initial = state @ dx
    wall = np.zeros(3)
    boundary = np.zeros(3)
    cfl_max, min_exit_pa = 0., P0
    for i in range(1, steps + 1):
        wall[1] += brake(state, dx, dt / 2, darcy)
        f1, a1, p1 = fluxes(state, dx, distance)
        stage = state - dt / dx * np.diff(f1)
        f2, a2, p2 = fluxes(stage, dx, distance)
        cfl_max = max(cfl_max, max(a1, a2) * dt / dx.min())
        require(cfl_max <= CFL, "CFL dépassé")
        min_exit_pa = min(min_exit_pa, p1, p2)
        f = (f1 + f2) / 2
        state -= dt / dx * np.diff(f)
        boundary += dt * (f[:, 0] - f[:, -1])
        wall[1] += brake(state, dx, dt / 2, darcy)
        pressure[i] = np.interp(positions, centers, primitive(state)[2])
    final = state @ dx
    balance = dict(steps=steps, cfl_bound=float(cfl_max), min_exit_pa=float(min_exit_pa))
    for label, term in (("initial", initial), ("final", final), ("boundary", boundary),
                        ("wall", wall), ("residual", final - initial - boundary - wall)):
        balance[label] = dict(zip(("kg", "kg_m_s", "j"), (AREA * term).tolist()))
    return times, pressure, balance
