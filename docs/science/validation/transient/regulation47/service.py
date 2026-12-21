"""Continuous valve control, two reflecting boundaries, signed Darcy loss.

Integer endpoint arithmetic in SI units times S. See preuve.md.
"""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "regulation46"))
from contact import ROOT_PI, S, ZERO, add, difference as sub, divide, profile, require
sys.path.pop(0)

# Excess draw, 200 times Darcy factor, cutback, stroke
CASES = {"A": (4*S, 4, 5, 2), "B": (9*S//2, 6, 4, 4)}


def point(x):
    return x, x


def widen(a, e):
    return a[0]-e, a[1]+e


def hull(a, b):
    return min(a[0], b[0]), max(a[1], b[1])


def times(a, b):
    p = a[0]*b[0], a[0]*b[1], a[1]*b[0], a[1]*b[1]
    return min(p)//S, -(-max(p)//S)


def ratio(a, b):
    require(b[0] > 0, "pression non positive")
    return (a[0]*S // b[int(a[0] >= 0)],
            -(-a[1]*S // b[int(a[1] < 0)]))


def absolute(a):
    x, y = abs(a[0]), abs(a[1])
    return (0 if a[0] <= 0 <= a[1] else min(x, y)), max(x, y)


def fields(r, left, p0):
    return add(point(3*S), divide(add(r, left), 2)), add(p0, divide(sub(r, left), 2))


def source(q, p, p0, c):
    return times(c, sub(ratio(point(9*S), p0), ratio(times(q, absolute(q)), p)))


def tube(start, slope, n):
    return add(start, divide(hull(slope, ZERO), n))


def transport(initial, derivative, n, half=False):
    """Propagate a transverse derivative, possibly from the diagonal."""
    return add(initial, divide(hull(ZERO, derivative) if half else derivative, n))


def quadrature(start, slope, end, ds, n):
    e = 1 + (ds[1]-ds[0])//(8*n*n)
    return widen(add(start, divide(add(slope, end), 2*n)), e)


def tank(y, before, after, d, ddy, n):
    # y' = d - r - y/4
    e = 1 + (ddy[1]-ddy[0])//(8*n*n)
    return divide(((8*n-1)*y[0]+8*d-4*(before[1]+after[1])-8*n*e,
                   (8*n-1)*y[1]+8*d-4*(before[0]+after[0])+8*n*e), 8*n+1)


def valve(t, events, travel, n):
    """Return twice the excess supply at t, and its derivative on [t-h,t]."""
    value = slope = ZERO
    for i, (a, b) in enumerate(events):
        if t < a:
            break
        sign = 1 if i % 2 == 0 else -1
        ramp = min(max(t-b, 0), S*travel), min(t-a, S*travel)
        rate = point(4*S//travel)
        if t-S//n >= b + S*travel:
            rate = ZERO
        elif t-S//n < b or t > a + S*travel:
            rate = hull(rate, ZERO)
        op = add if sign > 0 else sub
        value = op(value, divide((4*ramp[0], 4*ramp[1]), travel))
        slope = op(slope, rate)
    return value, slope


def orders(history, n, travel):
    """Isolate all threshold crossings on the tank history available so far."""
    events = []
    start = None
    h = S//n
    for j, (y, dy, box, _) in enumerate(history, 1):
        up = len(events) % 2 == 0
        level = 5*S if up else 3*S
        if start is None and (box[1] < level if up else box[0] > level):
            continue
        require(dy[0] > 0 if up else dy[1] < 0, "franchissement ambigu")
        if start is None:
            start = j-1
        if (up and y[0] < level) or (not up and y[1] > level):
            continue
        # The chord between the certain sides of the crossing. A change
        # in draw within the chord would invalidate the curvature bound.
        orig = history[start-1][0] if start else ZERO
        curvature = max(absolute(z[3])[1] for z in history[start:j])
        err = 1 + curvature*(j-start)**2//(8*n*n)
        if not up:
            orig, y, level = sub(ZERO, orig), sub(ZERO, y), -level
        require(orig[1] < level <= y[0], "corde non orientée")
        lo = max(0, (level-err-orig[1])*(j-start)*h//(y[1]-orig[1]))
        hi = min((j-start)*h, -(-(level+err-orig[0])*(j-start)*h//(y[0]-orig[0])))
        event = add(point(start*h), (lo, hi))
        require(event[0] <= event[1] and
                (not events or events[-1][1]+travel*S < event[0]), "courses superposées")
        events.append(event)
        start = None
    return events, start


def check_ports(box, flow, draw):
    require(box[1] < 12*S and box[0] > -750*S, "butée de stock")
    require(flow[1] < 10*S and draw+max(0, -flow[0]) < 10*S, "saturation de port")


def solve(case, n, friction=True):
    require(case in CASES and n in (20, 40), "hors protocole")
    peak, factor, cut, travel = CASES[case]
    k = tuple(z*factor if friction else 0 for z in ROOT_PI)
    c = divide(k, 2)
    ref = [profile(k, i, n) for i in range(8*n+1)]
    # At (u,v) store r, l, g, transverse derivatives r_v and l_u on
    # the incoming edges (v-h,v] and (u-h,u], respectively.
    equilibrium = ZERO, ZERO, ZERO, ZERO, ZERO
    prev = {i: equilibrium for i in range(-4*n, 1)}
    y = ZERO
    history = []
    events = []
    flows = []
    h = S//n
    for j in range(1, 20*n+1):
        row = {0: equilibrium} if j <= 4*n else {}
        if j == 4*n:
            row.update({i: equilibrium for i in range(-4*n, 0)})
        for i in range(1 if j <= 4*n else j-8*n, min(j, 32*n-j)+1):
            m = j-i
            head, tail = m == 8*n, m == 0
            corner = prev[i-1]
            # Bootstrap |g| < 1, |r_v|,|l_u| < 15, |g_u|,|g_v| < 1.
            p0 = ref[max(0, m-1)][0], ref[min(8*n, m+1)][1]
            if head:
                val, rate = valve((j-4*n)*h, events, travel, n)
                lu = widen(prev[i][4], h)
                rv = widen(sub(rate, lu), 2*S+h)
            elif tail:
                d = peak if j <= cut*n else 0
                rv = widen(row[i-1][3], h)
                dy = sub(sub(point(d), widen(corner[0], 16*h)), divide(widen(y, 15*h), 4))
                require(absolute(dy)[1] < 15*S, "vitesse de cuve")
                lu = widen(add(rv, divide(dy, 2)), h)
            else:
                rv = widen(row[i-1][3], h)
                lu = widen(prev[i][4], h)
            require(max(absolute(rv)[1], absolute(lu)[1]) < 15*S, "pente transverse")
            r_box = widen(tube(corner[0], rv, n), h)
            l_box = widen(tube(corner[1], lu, n), h)
            q, p = fields(r_box, l_box, p0)
            g = source(q, p, p0, c)
            require(absolute(g)[1] < S and p[0] > 2700*S, "domaine de la conduite")
            if head:
                require(p[1] < 3000*S, "vanne hors régime critique")
                rv = widen(sub(rate, add(lu, add(g, g))), h)
            if tail:
                r_box = tube(tube(corner[0], rv, n), g, n)
                dy = sub(sub(point(d), r_box), divide(tube(y, dy, n), 4))
                lu = widen(add(rv, divide(dy, 2)), h)
                ddy = sub(sub(ZERO, add(g, rv)), divide(dy, 4))

            # Differentiate q|q| even on a rectangle containing q=0.
            a = times(c, ratio(absolute(q), p))
            b = times(a, ratio(q, p))
            gr = sub(divide(b, 2), a)
            gl = sub(ZERO, add(a, divide(b, 2)))
            gp = sub(b, ratio(ratio(times(c, point(9*S)), p0), p0))
            corr = times(gp, ratio(times(c, point(9*S)), p0))
            gu = sub(add(times(gr, g), times(gl, lu)), corr)
            gv = add(add(times(gr, rv), times(gl, g)), corr)
            require(max(absolute(gu)[1], absolute(gv)[1]) < S, "dérivée de source")
            if not head:
                r0, _, g0, dr, _ = row[i-1]
                rv_out = transport(dr, gv, n)
                r = add(r0, divide(add(g0, divide(gu, 2*n)), n))
            if not tail:
                _, l0, g1, _, dl = prev[i]
                lu_out = transport(dl, gu, n)
                left = add(l0, divide(add(g1, divide(gv, 2*n)), n))
            if head:
                r = sub(val, left)
                rv_out = transport(sub(rate, add(lu, add(g, g))), gv, n, True)
            if tail:
                y1 = tank(y, corner[0], r, d, ddy, n)
                left = add(r, divide(y1, 2))
                lu_out = transport(add(rv, divide(dy, 2)), gu, n, True)
            end = source(*fields(r, left, ref[m]), ref[m], c)
            if not head:
                r = quadrature(r0, g0, end, gu, n)
            if not tail:
                left = quadrature(l0, g1, end, gv, n)
            if head:
                r = sub(val, left)
            if tail:
                box = tube(y, dy, n)
                flow = sub(point(3*S+d), dy)
                check_ports(box, flow, 3*S+d)
                y = tank(y, corner[0], r, d, ddy, n)
                left = add(r, divide(y, 2))
                history.append((y, dy, box, ddy))
                flows.append((flow, add(point(3*S), add(r, divide(y, 4)))))
                events, pending = orders(history, n, travel)
                require(j != cut*n or pending is None, "passage à cheval sur le repli")
                require(pending is None or j-pending < 4*n, "commande non résolue à la vanne")
            end = source(*fields(r, left, ref[m]), ref[m], c)
            row[i] = r, left, end, rv_out, lu_out
        prev = row
    require(pending is None and len(events) == 3, "séquence incomplète")
    return events, history, flows


# Published regulation42 values. Euler 256 ticks are exact multiples
# of 1/64 s. The historical MOC orders are rounded to microseconds.
# The Euler 64/128/256 and MOC 2048 final stocks are given in grams
# above the 11238 kg lower limit. Only A reports the final MOC stock.
DATA = {
    "A": ([97, 483, 887], [1498047, 7535156, 13849609], [2023, 1536, 1284], 998),
    "B": ([84, 487, 987], [1300781, 7601563, 15386719], [6432, 6242, 6096], None),
}


def micro(a):
    return list(divide(a, S//10**6))


def overlap(a, b):
    require(max(a[0], b[0]) <= min(a[1], b[1]), "encadrements disjoints")


def report(case):
    previous = json.loads((HERE.parent/"regulation46"/"resultats.json").read_text())[case]
    grids = {}
    for n in (20, 40):
        events, history, flows = solve(case, n)
        reserve = sub(point(12*S), history[-1][0])
        minimum = (12*S-max(z[2][1] for z in history), 12*S-max(z[0][0] for z in history))
        flow = min(f[0] for f, _ in flows), min(q[1] for _, q in flows)
        grids[str(n)] = dict(events_us=list(map(micro, events)), final_margin_mg=micro(reserve),
                             minimum_margin_mg=micro(minimum), minimum_flow_mg_s=micro(flow))
        overlap(micro(events[0]), previous["grids"][str(n)]["opening_us"])
        bounds = [*events, reserve, minimum, flow]
        if n == 20:
            coarse = bounds
        else:
            for a, b in zip(coarse, bounds):
                overlap(a, b)
    require(events[2][1]-events[2][0] <= S//20 and reserve[1]-reserve[0] <= S//10,
            "précision insuffisante")
    require(events[2][0] > 12*S, "arrivée possible avant la fin")
    require(flow[1] < 0 if case == "A" else flow[0] > 0, "sens de débit non résolu")
    ticks, moc, grams, ref = DATA[case]
    euler = [micro(sub(point(t*S//64), event)) for t, event in zip(ticks, events)]
    moc_diff = [micro(sub(widen(point(t*10**6), 500000), event)) for t, event in zip(moc, events)]

    def error(g):
        return micro(sub(widen(point(g*10**9), 500000000), reserve))

    peak, _, cut, travel = CASES[case]
    return dict(grids=grids, delivery_kg=48+peak*cut//S,
                end_stroke_us=micro(add(events[2], point(travel*S))),
                first_possible_effect_us=micro(add(events[2], point(4*S))),
                euler_minus_continuous_us=euler, moc_minus_continuous_us=moc_diff,
                final_euler_minus_continuous_mg=list(map(error, grams)),
                final_moc_minus_continuous_mg=error(ref) if ref is not None else None)


if __name__ == "__main__":
    print(json.dumps({case: report(case) for case in CASES}, indent=2))
