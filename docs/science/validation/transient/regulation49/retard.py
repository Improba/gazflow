"""R05, contrôle retardé d'une cuve par caractéristiques encadrées."""
from pathlib import Path
import json
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "regulation47"))
from service import (CASES, ROOT_PI, S, ZERO, absolute, add, divide, fields,
                     hull, micro, orders, overlap, point, profile, quadrature,
                     ratio, require, source, sub, tank, times, transport, tube,
                     valve, widen)
sys.path.pop(0)

MS = S//1000
HORIZONS = (16, 20, 24)
TRIALS = [(i, i) for i in range(0, 451, 50)] + [(200, 0), (0, 200), (400, 0), (0, 400)]


def bounds(y, y1, dy, ddy, n):
    # Intersection des bornes unilatérales et de la corde élargie.
    e = 1 + absolute(ddy)[1]//(8*n*n)
    boxes = tube(y, dy, n), tube(y1, sub(ZERO, dy), n), widen(hull(y, y1), e)
    box = max(x[0] for x in boxes), min(x[1] for x in boxes)
    require(box[0] <= box[1], "encadrement vide")
    return box


def advance(corner, incoming_r, incoming_l, ref, m, c, n, ramp, y, d):
    """Un carré ou triangle de la grille de la campagne 47."""
    h = S//n
    head, tail = ramp is not None, d is not None
    # Hypothèses de continuation sur la cellule : |g| < 1, |r_v|,|l_u| < 15, |g_u|,|g_v| < 1.
    p0 = ref[max(0, m-1)][0], ref[min(8*n, m+1)][1]
    if head:
        val, rate = ramp
        lu = widen(incoming_l[4], h)
        rv = widen(sub(rate, lu), 2*S+h)
    elif tail:
        rv = widen(incoming_r[3], h)
        dy = sub(sub(point(d), widen(corner[0], 16*h)), divide(widen(y, 15*h), 4))
        require(absolute(dy)[1] < 15*S, "vitesse de cuve")
        lu = widen(add(rv, divide(dy, 2)), h)
    else:
        rv = widen(incoming_r[3], h)
        lu = widen(incoming_l[4], h)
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

    # La dérivée de q|q| reste définie à q = 0.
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
        r0, _, g0, dr, _ = incoming_r
        rv_out = transport(dr, gv, n)
        r = add(r0, divide(add(g0, divide(gu, 2*n)), n))
    if not tail:
        _, l0, g1, _, dl = incoming_l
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
        y1 = tank(y, corner[0], r, d, ddy, n)
        left = add(r, divide(y1, 2))
        entry = y1, dy, bounds(y, y1, dy, ddy, n), ddy
    end = source(*fields(r, left, ref[m]), ref[m], c)
    return (r, left, end, rv_out, lu_out), entry if tail else None


def stroke(t, events, travel, n):
    """Réutiliser les rampes simples tant qu'elles sont disjointes."""
    if all(b[0] >= a[1]+travel*S for a, b in zip(events, events[1:])):
        return valve(t, events, travel, n)
    # La quatrième commande peut interrompre la troisième course.
    require(len(events) == 4 and events[2][1] < events[3][0]
            and events[1][1]+travel*S < events[2][0]
            and events[0][1]+travel*S < events[1][0], "ordre de course")
    opening, closing = events[2:]
    if t < closing[0]:
        return valve(t, events[:3], travel, n)
    # Durée équivalente de montée jusqu'au rappel, plafonnée à une course.
    up = sub(closing, opening)
    top = min(travel*S, up[0]), min(travel*S, up[1])
    down = max(0, t-closing[1]), t-closing[0]
    rem = sub(top, down)
    speed = 4*S//travel
    value = max(0, rem[0])*4//travel, max(0, rem[1])*4//travel
    rate = point(-speed)
    start = t-S//n
    if start >= closing[1]+top[1]:
        rate = ZERO
    elif t > closing[0]+top[0]:
        rate = hull(rate, ZERO)
    if start < closing[1]:
        prior, old_rate = valve(t, events[:3], travel, n)
        value, rate = hull(prior, value), hull(old_rate, rate)
    return value, rate


def solve(case, measure, fallback, n=20, friction=True):
    require(case in CASES and n in (20, 40) and (measure, fallback) in TRIALS,
            "hors protocole")
    peak, factor, cut, travel = CASES[case]
    k = tuple(z*factor if friction else 0 for z in ROOT_PI)
    c = divide(k, 2)
    ref = [profile(k, i, n) for i in range(8*n+1)]
    equilibrium = ZERO, ZERO, ZERO, ZERO, ZERO
    prev = {i: equilibrium for i in range(-4*n, 1)}
    y = ZERO
    history = []
    events = []
    h = S//n
    cut_at = cut*S+fallback*MS
    require(cut_at % h == 0, "repli hors nœud")
    pending = first = stop = None
    end = HORIZONS[-1]*n
    for j in range(1, (HORIZONS[-1]+4)*n+1):
        row = {0: equilibrium} if j <= 4*n else {}
        if j == 4*n:
            row.update({i: equilibrium for i in range(-4*n, 0)})
        for i in range(1 if j <= 4*n else j-8*n, min(j, 2*end-j)+1):
            m = j-i
            ramp = stroke((j-4*n)*h, events, travel, n) if m == 8*n else None
            d = (peak if j*h <= cut_at else 0) if m == 0 else None
            row[i], entry = advance(prev[i-1], row.get(i-1), prev.get(i),
                                    ref, m, c, n, ramp, y, d)
            if entry is not None:
                y, dy, box, _ = entry
                flow = sub(point(3*S+d), dy)
                require(box[0] > -750*S, "stock supérieur")
                require(flow[1] < 10*S and 3*S+d+max(0, -flow[0]) < 10*S,
                        "saturation possible")
                history.append(entry)
                if box[1] >= 12*S and first is None:
                    first = (j-1)*h
                if y[0] > 12*S:
                    require(box[0] > 5*S, "commande possible au contact")
                    stop, end = j*h, j
                    break
                crossings, pending = orders(history, n, 0)
                events = [add(x, point(measure*MS)) for x in crossings]
                require(j*h != cut_at or pending is None, "passage au repli")
                require(pending is None or j-pending < 4*n, "commande non résolue")
        prev = row
        if j == end+4*n:
            break
    require(pending is None, "ordre non résolu")
    return events, history, None if first is None else (first, stop)


def margin(history):
    return (12*S-max(z[2][1] for z in history),
            12*S-max(z[0][0] for z in history))


def contact(history, interval, n):
    """Borner le premier contact par monotonie sur les segments suspects."""
    a, b = interval
    h = S//n
    i, j = a//h, b//h
    slopes = [z[1] for z in history[i:j]]
    require(i > 0 and min(dy[0] for dy in slopes) > 0, "contact non orienté")
    start = history[i-1][0]
    finish = history[j-1][0]
    require(start[1] < 12*S < finish[0], "contact non prouvé")
    lo = a+(12*S-start[1])*S//max(dy[1] for dy in slopes)
    hi = min(b, a - (-(12*S-start[0])*S//min(dy[0] for dy in slopes)))
    require(lo <= hi, "contact vide")
    return micro((lo, hi))


def previous(campaign, case, n):
    path = HERE.parent/f"regulation{campaign}"/"resultats.json"
    return json.loads(path.read_text())[case]["grids"][str(n)]


def trial(case, m, b, n):
    peak, _, cut, _ = CASES[case]
    events, history, crossing = solve(case, m, b, n)
    ref = previous(46, case, 40)
    overlap(micro(sub(events[0], point(m*MS))), ref["opening_us"])
    result = dict(orders_us=list(map(micro, events)))
    if len(events) >= 3:
        result["wave_us"] = micro(add(events[2], point(4*S)))
    if crossing is not None:
        if crossing[1] is None:
            result["uncertain_from_us"] = crossing[0]//10**6
        else:
            bracket = contact(history, crossing, n)
            if cut*10**6+b*1000 > ref["contact_us"][1]:
                overlap(bracket, ref["contact_us"])
                bracket = ref["contact_us"]
            result["contact_us"] = bracket
    for t in HORIZONS:
        if crossing is not None and t*S > crossing[0]:
            continue
        segment = history[:t*n]
        require(len(segment) == t*n, "horizon incomplet")
        low = micro(margin(segment))
        require(low[0] > 0, "marge indécidable")
        final = micro(sub(point(12*S), segment[-1][0]))
        result[str(t)] = dict(served_g=3000*t+peak*(1000*cut+b)//S,
                              min_mg=low, final_mg=final)
    if m == b == 0:
        ref = previous(47, case, n)
        for actual, expected in zip(result["orders_us"][:3], ref["events_us"], strict=True):
            overlap(actual, expected)
        overlap(result["16"]["final_mg"], ref["final_margin_mg"])
        overlap(result["16"]["min_mg"], ref["minimum_margin_mg"])
    return result


def compare(coarse, fine):
    require(coarse.keys() == fine.keys(), "conclusions différentes")
    for key in coarse:
        if key == "orders_us":
            for a, b in zip(coarse[key], fine[key], strict=True):
                overlap(a, b)
        elif key in ("wave_us", "contact_us"):
            overlap(coarse[key], fine[key])
        else:
            require(coarse[key]["served_g"] == fine[key]["served_g"], "services différents")
            for name in ("min_mg", "final_mg"):
                overlap(coarse[key][name], fine[key][name])


def report(run=trial):
    rows = []
    for case in CASES:
        ref = previous(46, case, 40)
        require(ref["opening_us"][0]+4_000_000 > ref["contact_us"][1],
                "la vanne pourrait agir sur le premier contact")
        for m, b in TRIALS:
            coarse = run(case, m, b, 20)
            row = dict(case=case, measure_ms=m, fallback_ms=b, grid20=coarse)
            pair = (m, b)
            lead = ref["contact_us"][0] - CASES[case][2]*10**6
            limit = 50*(lead//50_000)
            if (pair in ((0, 0), (limit, limit)) or "uncertain_from_us" in coarse or
                    ("contact_us" in coarse and "16" in coarse)):
                fine = run(case, m, b, 40)
                if "uncertain_from_us" not in coarse:
                    compare(coarse, fine)
                row["grid40"] = fine
            rows.append(row)
    return rows


def render(rows):
    return "[\n" + ",\n".join("  "+json.dumps(row) for row in rows) + "\n]"


if __name__ == "__main__":
    print(render(report()))
