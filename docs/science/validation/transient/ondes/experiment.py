"""Étude de réfutation à fronts décalés. Aucun lien au solveur de réseau."""
import hashlib
import json
import math
from pathlib import Path
import sys
from transport import Pipe

PROTOCOL = 'd8ee71064f5ac84c2f94e6a5368895c180a1e924569d21234ffc2a6655f0f209'
CONFIG = dict(length_m=1600, diameter_m=.8, p0_pa=3_000_000, temperature_k=320,
              specific_gas_constant_j_kg_k=500, roughness_m=1.e-5)
PHASES = {'A': (5/128, 6+89/128), 'B': (3/128, 6+95/128)}
GRIDS = (32, 64, 128, 256)
DATES = (8, 12, 16)
FIELDS = ('pressure_pa', 'flow_kg_s')
Z = 400 / (math.pi*.4**2)


def wave(t, a, f):
    """Trace gauche du signal émis. Aucune onde de retour avant f < 8 s."""
    x = t % 8
    return -1000*min(1., (x-a)/2) if t > 0 and a < x <= f else 0.


def primitive(t, a, f):
    """Intégrale du signal depuis le repos, période de réflexion 8 s."""
    if t <= 0:
        return 0.
    turns, x = divmod(t, 8)
    width = max(0., min(x, f)-a)
    area = min(2., width)**2/4 + max(0., width-2.)
    return -1000*(turns*(f-a-1) + area)


def exact(t, n, a, f):
    """Champs relatifs moyens par maille. Coordonnée en secondes acoustiques."""
    h = 4/n
    def average(x):
        return (primitive(x+h, a, f)-primitive(x, a, f))/h
    rows = []
    for i in range(n):
        r = average(t-(i+1)*h)
        l = average(t-8+i*h)
        rows.append(((r+l)/2, (r-l)/(2*Z)))
    return rows


def restrict(rows):
    return [tuple((a+b)/2 for a, b in zip(left, right, strict=True))
            for left, right in zip(rows[::2], rows[1::2], strict=True)]


def errors(fields, target):
    return {name: max(math.fsum(abs(x[k]-y[k])
                               for x, y in zip(fields[t], target[t], strict=True))
                      / len(fields[t]) for t in DATES)
            for k, name in enumerate(FIELDS)}


def simulate(a, f, friction, n):
    source = [(0, 3e6), (a, 3e6), (a+2, 3e6-500), (f, 3e6-500)]
    pipe = Pipe(dict(CONFIG, source_pa=source), n, friction)
    m0 = pipe.stock()
    dt = 6/n
    fields, defects = {}, []
    local = drift = wall = overshoot = peak = 0.
    closed_mass = peak_time = None
    for target in (a, a+2, f, *DATES):
        while pipe.t < target:
            closed = pipe.t >= f
            end = min(target, pipe.t+dt)
            h = end-pipe.t
            s = pipe.advance(end, closed)
            if not all(map(math.isfinite, vars(s).values())):
                raise ArithmeticError('état non fini')
            defects.append(s.defect_kg)
            local = max(local, s.local_defect_kg)
            wall = max(wall, abs(s.outlet_kg/h))
            if closed:
                drift = max(drift, abs(s.mass-closed_mass))
                wall = max(wall, abs(s.flow), abs(s.inlet_kg/h))
            if not friction:
                overshoot = max(overshoot, max(pipe.r), max(pipe.l),
                                -1000-min(pipe.r), -1000-min(pipe.l))
                if end > 8:
                    deviation = abs(s.outlet_pa-3e6-wave(end-4, a, f))
                    if deviation > peak:
                        peak, peak_time = deviation, end
        if target == f:
            closed_mass = s.mass
        if target in DATES:
            fields[target] = [((r+l)/2, (r-l)/(2*pipe.z))
                              for r, l in zip(pipe.r, pipe.l, strict=True)]
    checks = dict(cell_relative=local*n/m0, step_relative=max(map(abs, defects))/m0,
                  final_relative=abs(math.fsum(defects))/m0, drift_kg=drift, wall_kg_s=wall)
    limits = dict(cell_relative=1.e-12, step_relative=1.e-12, final_relative=1.e-11,
                  drift_kg=1.e-7, wall_kg_s=1.e-9)
    if not friction:
        checks['overshoot_pa'] = overshoot
        limits['overshoot_pa'] = 1.e-8
    failed = [key for key, limit in limits.items() if not checks[key] <= limit]
    row = dict(n=n, steps=len(defects), checks=checks, failures=failed)
    if not friction:
        row['outlet_peak_after_8_pa'] = peak
        row['peak_time_s'] = peak_time
    return row, fields


def series(a, f, friction):
    fields = {}
    rows = []
    for n in GRIDS:
        row, fields[n] = simulate(a, f, friction, n)
        rows.append(row)
    prev = None
    for row in rows:
        n = row['n']
        if friction and 2*n not in fields:
            break
        if friction:
            target = {t: restrict(fields[2*n][t]) for t in DATES}
        else:
            target = {t: exact(t, n, a, f) for t in DATES}
        diff = errors(fields[n], target)
        row['l1'] = diff
        if prev is not None:
            row['ratio'] = {key: diff[key]/prev[key] for key in FIELDS}
            for key, ratio in row['ratio'].items():
                if not ratio <= 1/math.sqrt(2):
                    row['failures'].append('ratio '+key)
        prev = diff
    return rows


def source_only(q):
    rho, area = 3e6/400**2, math.pi*.4**2
    darcy = (2*math.log10(3.7*.8/1e-5))**-2
    expected = q/(1+darcy*abs(q)*20/(2*.8*area*rho))
    rows = []
    previous = None
    for count in (16, 32, 64, 128):
        p = Pipe(dict(CONFIG, source_pa=[]), 1)
        p.r[0], p.l[0] = p.z*q, -p.z*q
        flow = q
        failed = set()
        for _ in range(count):
            p.relax(20/count)
            value = (p.r[0]-p.l[0])/(2*p.z)
            if not 0 < value/flow < 1:
                failed.add('dissipation')
            if p.r[0]+p.l[0] != 0:
                failed.add('pression')
            flow = value
        diff = abs(flow-expected)
        if previous is not None and not diff <= .5*previous:
            failed.add('convergence')
        rows.append(dict(steps=count, error_kg_s=diff, failures=sorted(failed)))
        previous = diff
    return rows


def experiment():
    protocol = Path(__file__).with_name('protocole.md').read_bytes().replace(b'\r\n', b'\n')
    if hashlib.sha256(protocol).hexdigest() != PROTOCOL:
        raise ValueError('protocole modifié')
    studies = {phase+suffix: series(a, f, friction)
               for phase, (a, f) in PHASES.items()
               for suffix, friction in (('_ideal', False), ('_drag', True))}
    studies.update(source_plus=source_only(1.), source_minus=source_only(-1.))
    failures = sum(len(row['failures']) for rows in studies.values() for row in rows)
    return dict(protocol_sha256=PROTOCOL, studies=studies, failures=failures)


if __name__ == '__main__':
    result = experiment()
    print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    sys.exit(1 if result['failures'] else 0)
