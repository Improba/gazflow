"""Experimental CH4/CO2 dissociation on liquid water, never an E08 risk decision.

T in K, absolute pressures and fugacities in kPa, y = CO2 mole fraction
in the equilibrium gas on a dry basis. See melanges54 for assumptions.
"""
from math import exp, expm1, isfinite, log, log1p, sqrt

from equilibrium import number

R = 8.31446261815324  # J/(mol K)
LOW, HIGH = 273.49, 283.0
P_MIN, P_MAX = 1000, 8000


def _check(t, y):
    if (not number(t) or not LOW <= t < HIGH or not number(y) or not 0 <= y <= 1):
        raise ValueError("outside temperature or gas fraction range")


def _pr(t, p, tc, pc, omega):
    tr = t / tc
    k = 0.37464 + 1.54226 * omega - 0.26992 * omega**2
    alpha = (1 + k * (1 - sqrt(tr)))**2
    return 0.45724 * alpha * p / (pc * tr**2), 0.07780 * p / (pc * tr)


def _vapor_z(a, b):
    # PR polynomial on its last increasing branch. Reject dense roots.
    c2, c1, c0 = b - 1, a - 3*b*b - 2*b, b*(b*b + b - a)
    lo = max(0.5, (-c2 + sqrt(max(0., c2*c2 - 3*c1))) / 3)

    def cubic(z):
        return ((z + c2)*z + c1)*z + c0

    z = 1.0
    if lo >= z or cubic(lo) >= 0 or cubic(z) <= 0:
        raise ValueError("vapor root not bracketed")
    # Convex beyond the last stationary point, Newton from above.
    for _ in range(24):
        z -= cubic(z) / ((3*z + 2*c2)*z + c1)
        if z > lo and abs(cubic(z)) < 1e-14:
            return z
    raise ValueError("unresolved gas compressibility")


def fugacities(t, p, y):
    """Peng-Robinson CH4 and CO2 fugacities on the imposed vapor branch."""
    _check(t, y)
    if not number(p) or not P_MIN <= p <= P_MAX:
        raise ValueError("outside comparison pressures")
    am, bm = _pr(t, p, 190.564, 4599.2, 0.01142)
    ac, bc = _pr(t, p, 304.1282, 7377.3, 0.22394)
    cross = (1 - 0.0919) * sqrt(am * ac)
    m = 1 - y
    sm, sc = m*am + y*cross, m*cross + y*ac
    a, b = m*sm + y*sc, m*bm + y*bc
    z = _vapor_z(a, b)
    attraction = a / (2*sqrt(2)*b) * log((z+b+sqrt(2)*b) / (z+b-sqrt(2)*b))

    def phi(bi, si):
        return exp(bi/b * (z-1) - log(z-b) - attraction * (2*si/a - bi/b))

    return m*p*phi(bm, sm), y*p*phi(bc, sc)


def _water(t, p, fm, fc):
    # Empty lattice relative to liquid water, divided by RT.
    # Integrate (h0 + cp0*dT + slope*dT^2/2) / T^2 analytically.
    t0 = 273.15
    h0, cp0, slope = -4622., -38.13, 0.141
    integral = ((h0 - cp0*t0 + slope*t0**2/2) * (1/t0 - 1/t)
                + (cp0 - slope*t0) * log(t/t0) + slope*(t-t0)/2)
    pure = (1264/t0 - integral + 4.6e-3*p/t) / R
    # Henry solubilities in mol per kg of water per bar.
    hm = 0.0013 * exp(1900 * (1/t - 1/298.15))
    hc = 0.034 * exp(2600 * (1/t - 1/298.15))
    return pure + log1p(0.0180153 * (hm*fm + hc*fc) / 100)


def _cages(t, anchors):
    # Langmuir constants, inverse kPa. Pairs are ordered CH4, CO2.
    def constant(a, b):
        return a * exp(b/t) / (101.325*t)

    small = constant(0.0037237, 2708.8), constant(0.0011978, 2860.5)
    if anchors is None:
        large = constant(0.018372, 2737.9), constant(0.008507, 3277.9)
    else:
        def anchored(i, p):
            f = fugacities(t, p, i)
            # Impose the pure pressure for this guest at exactly this T.
            return expm1((23*_water(t, p, *f) - log1p(small[i]*f[i])) / 3) / f[i]

        pm, pc = anchors
        large = anchored(0, pm), anchored(1, pc)
    return small, large


def pressure(t, y, anchors=None):
    """First resolved dissociation pressure. Optional pure anchors (CH4, CO2) at T."""
    _check(t, y)
    (sm, sc), (lm, lc) = _cages(t, anchors)

    def residual(p):
        fm, fc = fugacities(t, p, y)
        occupied = (log1p(sm*fm + sc*fc) + 3*log1p(lm*fm + lc*fc)) / 23
        return occupied - _water(t, p, fm, fc)

    lo = P_MIN
    previous = residual(lo)
    if previous >= 0:
        return None
    for hi in range(P_MIN + 100, P_MAX + 1, 100):
        value = residual(hi)
        if not isfinite(value) or value <= previous:
            raise ValueError("non-increasing equilibrium residual")
        if value >= 0:
            break
        lo, previous = hi, value
    else:
        return None
    for _ in range(40):
        mid = (lo + hi) / 2
        if residual(mid) < 0:
            lo = mid
        else:
            hi = mid
    p = (lo + hi) / 2
    if not abs(residual(p)) < 1e-11:
        raise ValueError("unresolved dissociation pressure")
    return p
