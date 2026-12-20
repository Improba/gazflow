"""Oracles parfaits sans solveur de Riemann ni table de propriétés."""
from math import fsum, sqrt

G = 1.4
STAR = (5 / 6) ** 7
REST = (G, 0., 2.5)


def power_mean(a, b, k):
    """Mean of c^k for the affine sound speed c(x/t) on [a,b]."""
    x, y = (5 + a) / 6, (5 + b) / 6
    return fsum(x**i * y**(k - i) for i in range(k + 1)) / (k + 1)


def average(a, b):
    """Cell average of (rho, momentum, total energy) for p0=c0=1."""
    if not 0 <= a < b:
        raise ValueError("intervalle positif requis")
    if a >= 1:
        return REST
    stop = min(1., b)
    w = (stop - a) / (b - a)
    m5, m6, m7 = (power_mean(a, stop, k) for k in (5, 6, 7))
    fan = (G * m5, 7 * (m6 - m5), 20 * m7 - 35 * m6 + 17.5 * m5)
    return tuple(w * u + (1 - w) * r for u, r in zip(fan, REST, strict=True))


def primitives(u):
    r, m, energy = u
    v = m / r
    p = .4 * (energy - m * v / 2)
    return v, p, sqrt(G * p / r)


def outlet(u):
    v, p, c = primitives(u)
    cs = (5 * c - v) / 6
    ps = p * (cs / c)**7
    return ps, (-G * ps / cs, 2.4 * ps, -4.2 * ps * cs)


def first_step(lam):
    if not 0 < lam <= .225:
        raise ValueError("pas en dehors du domaine du témoin")
    # At t=dt the exact fan has not reached face 1. Its mean equals
    # the first Euler stage. Both minmod slopes then vanish at face 1.
    predictor = average(0., 1 / lam)
    v, p, c = primitives(predictor)
    r, m, energy = predictor
    f = (m, m * v + p, v * (energy + p))
    rest_flux = (0., 1., 0.)
    speed = max(abs(v) + c, 1.)
    inner = tuple(.5 * (l + h - speed * (b - a)) for l, h, a, b in
                  zip(f, rest_flux, predictor, REST, strict=True))
    ps, left = outlet(predictor)
    first = tuple(.5 * (a + b + lam * (fl - fr)) for a, b, fl, fr in
                  zip(REST, predictor, left, inner, strict=True))
    return ps, outlet(first)[0], first


if __name__ == "__main__":
    for lam in (.225, .1125, .05625):
        a,b,u = first_step(lam)
        print(f"{lam}  {a / STAR - 1:+.4%}  {b / STAR - 1:+.4%}")
