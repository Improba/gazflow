"""Contrôle du calcul Rust par les références E06, à partir de sa sortie texte."""

from collections import Counter, defaultdict
from itertools import pairwise
import json
from math import fsum, isfinite, log2
from pathlib import Path
import sys
import retour

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "detente"
sys.path[:0] = [str(BASE / name) for name in ("amorcage", "trajet")]
from initial import REST, average, primitives
from delais import NAMES, compare, sealed
from detente import nitrogen, require

GAS = nitrogen()
P = GAS.pressure_pa
V = GAS.area * GAS.length_m
SCALES = [P * V / GAS.c0**2, P * V / GAS.c0, P * V]
GRIDS = (64, 128, 256, 512)
AREA = [1., 1., .5, .5]
LENGTH = [1., .5, .25, .75]
START = [0., 0., .5, .5]
EARLY, END = 5/8, 2.5


def read_trace(lines):
    states, cells, probes = {}, defaultdict(list), defaultdict(list)
    for line in lines:
        tag, *fields = line.split()
        mode = fields.pop(0) if tag != "probe" else "tube"
        n, step = map(int, fields[:2])
        tau = step / (5 * n)
        values = list(map(float, fields[2:]))
        require(all(map(isfinite, values)), "trace non finie")
        if tag == "probe":
            require(n in (1024, 2048) and step == len(probes[n])+1 and len(values) == 12,
                    "trace de sondes incomplète")
            probes[n].append(values)
            continue
        require(values[0] in range(4), "indice de conduite")
        i = int(values.pop(0))
        key = mode, n, tau, i
        if tag == "cell":
            require(n in GRIDS and tau in (EARLY, END) and len(values) == 3, "profil inconnu")
            cells[key].append(values)
        else:
            require(tag == "state" and key not in states and len(values) == 14 + (i < 2)
                    and 0 < values[0] <= .45, "état ou CFL invalide")
            states[key] = values
    expected = {(mode, n, k/16, i)
                for mode in ("split", "darcy") for n in GRIDS
                for k in range(1, 41) for i in range(4)}
    profiles = {key for key in expected if key[2] in (EARLY, END)}
    expected.update(("mirror", 128, t, i) for t in (EARLY, END) for i in range(4))
    expected.update(("tube", n, t, 0) for n in (1024, 2048) for t in (EARLY, 1.))
    require(states.keys() == expected and cells.keys() == profiles, "trace incomplète")
    for key, rows in cells.items():
        _, n, _, i = key
        require(len(rows) == n * LENGTH[i], "taille de profil")
        for k in range(3):
            require(abs(fsum(u[k] for u in rows)/n - states[key][1+k])
                    < 1e-11, "inventaire et profil incohérents")
    return states, cells, probes


def balances(states):
    worst = [0.] * 3
    for mode, n, t in sorted({k[:3] for k in states}):
        rows = [states[mode, n, t, i] for i in range(1 if mode == "tube" else 4)]
        lengths = [1., .5, .5, .5] if mode == "mirror" else LENGTH
        for k, initial in enumerate(REST):
            def check(res):
                require(abs(res) < 1e-9, f"bilan {mode}, {n}, {t}, {k}")
                worst[k] = max(worst[k], abs(res) * SCALES[k])

            drag = [row[13] if k == 1 else 0. for row in rows]
            for i, row in enumerate(rows):
                if mode != "darcy":
                    require(row[13] == 0., "source inattendue")
                check(AREA[i] * (row[1+k] - initial * lengths[i] - row[4+k] + row[7+k] - drag[i]))
                if k != 1 and (i != 1 or len(rows) == 1):
                    require(row[7+k] == 0., "traversée du fond")
            if len(rows) == 4:
                _, stem, a, b = rows
                check(stem[7+k] - .5*(a[4+k]+b[4+k]))
                check(stem[1+k] + .5*(a[1+k]+b[1+k]) - initial - stem[4+k]
                      + .5*(a[7+k]+b[7+k]) - drag[1] - .5*(drag[2]+drag[3]))
    return dict(max_abs_kg_Ns_J=worst, cfl_max=max(s[0] for s in states.values()))


def profile(cells, n, t, side, mode="split"):
    errors = []
    for i in ([0] if side == 0 else [1, 2, 3]):
        coarse = cells[mode, n, t, i]
        for j, u in enumerate(coarse):
            if t == EARLY and mode == "split":
                ref = average((START[i]+j/n)/t, (START[i]+(j+1)/n)/t)
            else:
                fine = cells[mode, 2*n, t, i]
                ref = [(a+b)/2 for a, b in zip(fine[2*j], fine[2*j+1], strict=True)]
            errors.append(AREA[i] * abs(primitives(u)[1] - primitives(ref)[1]))
    return P * fsum(errors) / n


def convergence(errors):
    require(all(a > b > 0 for a, b in pairwise(errors)), f"non décroissant {errors}")
    return dict(errors=errors, orders=[log2(a/b) for a,b in pairwise(errors)])


def side_results(cells, states, side):
    exact = GAS.balance(EARLY * GAS.horizon)["released_kg"]
    early, late, masses, deficits = [], [], [], []
    for n in GRIDS:
        row = states["split", n, EARLY, side]
        early.append(profile(cells, n, EARLY, side))
        deficits.append(GAS.critical_pa - row[-1]*P)
        masses.append(abs(-row[4] * SCALES[0] - exact))
        if n < GRIDS[-1]:
            late.append(profile(cells, n, END, side))
    return dict(pre_L1_pa=convergence(early), pre_mass_error_kg=convergence(masses),
                pre_minimum_deficit_pa=deficits, post_L1_pa=convergence(late))


def history(states, n, step, mode="split"):
    t = step / 16
    tube, stem, short, long = [states[mode, n, t, i] for i in range(4)]
    inventories = []
    for k in range(3):
        inventories.append([tube[1+k] * SCALES[k],
                            (stem[1+k]+.5*(short[1+k]+long[1+k])) * SCALES[k]])
    return dict(ms=1000 * GAS.horizon * t, stock_kg=inventories[0],
                momentum_kg_m_s=inventories[1], energy_J=inventories[2],
                released_kg=[-v[4]*SCALES[0] for v in (tube, stem)],
                released_J=[-v[6]*SCALES[2] for v in (tube, stem)],
                drag_Ns=[tube[13]*SCALES[1], (stem[13]+.5*(short[13]+long[13]))*SCALES[1]],
                boundary_impulse_Ns=[(tube[5]-tube[8])*SCALES[1],
                            (stem[5]-.5*(short[8]+long[8]))*SCALES[1]],
                lips_pa=[v[12]*P for v in (tube, stem)],
                midpipes_pa=[tube[10]*P, stem[10]*P],
                last_cell_pa=[v[11]*P for v in (tube, stem, short, long)])


def observations(n, traces):
    data = json.loads(sealed(
        BASE / "trajet/delais.json",
        "d8d6946106472c2cded104c7c57fb2a35e499bcfe379b088c808a27643cc9b4c"))
    obs = data["observations"]
    end = data["source"]["window_us"][1]
    require(len(traces) == 5*n, "chronique incomplète")
    dt = GAS.horizon*1e6/(5*n)
    counts, paired, clipped, misses = Counter(), [], [], []
    for i, anchor in enumerate(obs["PT201"]["levels"]):
        drop = anchor["drop_bar"]
        target = 1 - drop*1e5/P

        def hit(j):
            a = 1.
            for k, row in enumerate(traces):
                b = row[j]
                if b <= target:
                    return dt*(k + (a-target)/(a-b))
                a = b
            return float("inf")

        origin = hit(0)
        require(origin+end-anchor["time_us"] < dt*len(traces), "fenêtre incomplète")
        for j, name in enumerate(NAMES[1:], 1):
            delay = hit(j)-origin
            result = compare(anchor, obs[name]["levels"][i], delay, end)
            kind = result["kind"]
            counts[kind] += 1
            delta = abs(result["difference_us"])
            clipped.append(delta)
            if kind == "paired":
                paired.append(delta)
            elif kind != "both_censored":
                misses.append([name, drop, kind, delta])
    require(len(clipped) == 55 and paired, "couverture")
    return dict(counts=counts, paired_mae_us=fsum(paired)/len(paired),
                clipped_mae_us=fsum(clipped)/len(clipped), inconsistent=misses)


def verify(lines):
    states, cells, probes = read_trace(lines)
    reflected = retour.errors({n:cells["split", n, END, 0] for n in GRIDS}, END)
    darcy = dict(final=[history(states, n, 40, "darcy") for n in GRIDS],
                 trajectory_512=[history(states, 512, k, "darcy") for k in range(1, 41)])
    for side, name in enumerate(("straight", "branched")):
        for t in (EARLY, END):
            diff = [profile(cells, n, t, side, "darcy") for n in GRIDS[:-1]]
            darcy[f"{name}_{t}_L1_pa"] = convergence(diff)
    return dict(grids=GRIDS,
                protocol="ec3b17070f50d8fc7a858ca556f8d0d5ee7531c97afd4309d9fdf3e74ac13cb8",
                controls=balances(states),
                reflected_pa=convergence([P*e for e in reflected]),
                reflected_wall_pa=P * (1-2*retour.wall(END))**7, darcy=darcy,
                straight=side_results(cells, states, 0),
                branched=side_results(cells, states, 1),
                final=[history(states, n, 40) for n in GRIDS],
                trajectory_512=[history(states, 512, k) for k in range(1, 41)],
                observations={n:observations(n, probes[n]) for n in (1024,2048)})


if __name__ == "__main__":
    report = verify(sys.stdin)
    sealed(HERE / "protocole.md", report["protocol"])
    sealed(HERE / "complement.md",
           "512148421f93f2fe2d9c298a316b40c36983ff89759ad44b6335f61e97a6323c")
    print(json.dumps(report, indent=2, allow_nan=False))
