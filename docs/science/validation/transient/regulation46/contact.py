"""Interval enclosures for the two sustained peaks in regulation42, SI units."""
from fractions import Fraction
from math import isqrt
import json

S = 10**12
ZERO = (0, 0)
P = 28125 * S // 10  # initial p/Z at the tank
ROOT_PI = (1772453850905, 1772453850906)
# excess draw (scaled), Darcy times 200, decision, published B07 contacts
# (microseconds), beginnings of refused steps (1/64 s), historical MOC
# contacts and second command at 2048 cells (microseconds).
CASES = {
    "A": (4 * S, 4, 5, [5554791, 5470749, 5436353], [352, 350, 347],
          [5413783, 5412435], 13849609),
    "B": (9 * S // 2, 6, 4, [4339432, 4324185, 4316661], [276, 276, 276],
          [4311269, 4310188], 15386719),
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def add(a, b):
    return a[0] + b[0], a[1] + b[1]


def divide(a, n):
    return a[0] // n, -(-a[1] // n)


def profile(k, offset, hz):
    """Enclose sqrt(P² + 9 K (v-u)), with v-u = offset / hz."""
    return tuple(isqrt(P * P + 9 * z * S * offset // hz) + i for i, z in enumerate(k))


def source(r, left, p0, k):
    """g = K/2 (9/P0 - q²/(p/Z)), along either characteristic."""
    q0 = 3 * S + (r[0] + left[0]) // 2
    q1 = 3 * S + (r[1] + left[1] + 1) // 2
    p_min = p0[0] + (r[0] - left[1]) // 2
    p_max = p0[1] + (r[1] - left[0] + 1) // 2
    require(q0 > 0 and p_min > 0, "source hors domaine positif")
    lo = 9 * S * S // p0[1] + (-q1 * q1) // p_min
    hi = -((-9 * S * S) // p0[0]) - q0 * q0 // p_max
    return divide((min(lo * k[0], lo * k[1]), max(hi * k[0], hi * k[1])), 2 * S)


def propagate(start, slope, hz, error, end_slope=None):
    if end_slope is None:
        change = divide(slope, hz)
    else:
        change = divide(add(slope, end_slope), 2 * hz)
    return start[0] + change[0] - error, start[1] + change[1] + error


def tank(y, before, after, d, hz):
    # y' = d - r - y/4. Trapezoidal defect <= (1/2) h³/12.
    e = 1 + S // (24 * hz**3)
    return divide(((8 * hz - 1) * y[0] + 8 * d - 4 * (before[1] + after[1]) - 8 * hz * e,
                   (8 * hz - 1) * y[1] + 8 * d - 4 * (before[0] + after[0]) + 8 * hz * e),
                  8 * hz + 1)


def losses(d, coefficient, hz):
    """Triangular sweep. Each row keeps the previous r and g at fixed v."""
    require(d in (4 * S, 9 * S // 2) and coefficient in (0, 4, 6)
            and hz in (20, 40), "hors protocole")
    n = 6 * hz
    k = tuple(coefficient * z for z in ROOT_PI)
    p0 = [profile(k, j, hz) for j in range(n + 1)]
    # Euler predictors: |g_u| <= 1/20, |g_v| <= 1/400.
    er, el = 1 + S // (40 * hz**2), 1 + S // (800 * hz**2)
    # Trapezoidal correctors: |g_uu| <= 1/25, |g_vv| <= 1/5000.
    tr, tl = 1 + S // (300 * hz**3), 1 + S // (60000 * hz**3)
    r = [ZERO] * (n + 1)
    g = [ZERO] * (n + 1)
    y = [ZERO]
    for i in range(1, n + 1):
        a = propagate(r[i], g[i], hz, er)
        b = add(a, divide(tank(y[-1], r[i - 1], a, d, hz), 2))
        r[i] = propagate(r[i], g[i], hz, tr, source(a, b, p0[0], k))
        y.append(tank(y[-1], r[i - 1], r[i], d, hz))
        left = add(r[i], divide(y[-1], 2))
        g[i] = source(r[i], left, p0[0], k)
        for j in range(i + 1, n + 1):
            a = propagate(r[j], g[j], hz, er)
            b = propagate(left, g[j - 1], hz, el)
            end = source(a, b, p0[j - i], k)
            r[j] = propagate(r[j], g[j], hz, tr, end)
            left = propagate(left, g[j - 1], hz, tl, end)
            g[j] = source(r[j], left, p0[j - i], k)
    return y


def crossing(y, target, hz):
    """Bracket in seconds. Use a single chord across all uncertain nodes."""
    level = target * S
    j = next(i for i, (lo, _) in enumerate(y) if lo >= level)
    i = max(i for i in range(j) if y[i][1] < level)
    e = Fraction(14 * S * (j - i)**2, 80 * hz**2)
    lo = max(0, (level - e - y[i][1]) / (y[j][1] - y[i][1]))
    hi = min(1, (level + e - y[i][0]) / (y[j][0] - y[i][0]))
    return tuple((Fraction(i) + (j - i) * z) / hz for z in (lo, hi))


def micro(interval):
    a, b = interval
    return [a * 10**6 // 1, -(-b * 10**6 // 1)]


def difference(a, b):
    return a[0] - b[1], a[1] - b[0]


def published(us):
    return Fraction(2 * us - 1, 2_000_000), Fraction(2 * us + 1, 2_000_000)


def run(case):
    d, k, decision, b07, starts, moc, second = CASES[case]
    grids = {}
    for hz in (20, 40):
        y = losses(d, k, hz)
        opening = crossing(y, 5, hz)
        contact = crossing(y, 12, hz)
        require(0 < opening[0] <= opening[1] < 4
                and decision < contact[0] <= contact[1] < min(8, 4 + opening[0])
                and 4 + opening[1] < 6, "causalité ou décision")
        if hz == 40:
            for a, b in ((opening, coarse_open), (contact, coarse_contact)):
                require(max(a[0], b[0]) <= min(a[1], b[1]), "grilles disjointes")
            require(contact[1] - contact[0] <= Fraction(1, 1000), "contact trop large")
        else:
            coarse_open, coarse_contact = opening, contact
        grids[str(hz)] = dict(opening_us=micro(opening), contact_us=micro(contact))
    reserve = difference((12 * S, 12 * S), y[decision * hz])
    require(reserve[0] > 0 and reserve[1] < S, "repli hors domaine")
    # Only for the sustained continuous trajectory and instantaneous cutback.
    last = []
    for hz in (16, 32, 64):
        tick = (contact[0] * hz) // 1
        require(decision < Fraction(tick, hz) < contact[0]
                and Fraction(tick + 1, hz) > contact[1], "contact à cheval sur un pas")
        last.append(tick * 1_000_000 // hz)
    return dict(grids=grids, decision_s=decision,
                reserve_mg=micro(tuple(Fraction(z, S) for z in reserve)),
                decision_lead_us=micro(difference(contact, (decision, decision))),
                last_tick_before_contact_us=last,
                b07_delay_us=[micro(difference(published(t), contact)) for t in b07],
                last_served_delay_us=[micro(difference((Fraction(t, 64),) * 2, contact))
                                      for t in starts],
                moc_delay_us=[micro(difference(published(t), contact)) for t in moc],
                second_wave_earliest_us=micro(tuple(t + 4 for t in published(second))))


if __name__ == "__main__":
    print(json.dumps({case: run(case) for case in CASES}, indent=2))
