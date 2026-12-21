"""Hodographe de deux détentes symétriques en gaz parfait γ = 7/5."""

from math import fsum


def time(r, s):
    c = 1-r-s
    z = r*s/c
    return (1 + 6*z + 6*z*z) / c**3


def position(r, s):
    def integral(u):
        b = s*(1-s)
        c = 1-u-s
        return ((-1-4*u+6*s)*time(u, s) + 2*(1-6*s+6*s*s)/c**2
                + 8*b*(1-2*s)/c**3 + 6*b*b/c**4)
    return 1 + integral(r) - integral(s)


def root(function, a, b):
    if not function(a) <= 0 <= function(b):
        raise ValueError("hors du domaine de l'hodographe")
    for _ in range(48):
        m = (a+b)/2
        if function(m) > 0:
            b = m
        else:
            a = m
    return (a+b)/2


def wall(t):
    return root(lambda r: time(r, r) - t, 0, 1/6)


def fixed_time(t):
    """Profil dans la zone réfléchie après le retour du premier front à la lèvre."""
    if not time(1/6, 0) <= t < time(1/6, 1/6):
        raise ValueError("instant hors domaine")
    r0 = wall(t)

    def coordinates(r):
        s = root(lambda u: time(r, u) - t, 0, 1/6)
        return position(r, s), s

    def pressure(x):
        r = root(lambda u: x-coordinates(u)[0], r0, 1/6)
        _, s = coordinates(r)
        return (1-r-s)**7

    return pressure


def errors(cells, t):
    exact = fixed_time(t)
    results = []
    for n, states in cells.items():
        local = []
        for j in range(n//4, n):
            rho, m, energy = states[j]
            p = .4*(energy - .5*m*m/rho)
            local.append(abs(p - exact((j+.5)/n)))
        results.append(fsum(local)/len(local))
    return results
