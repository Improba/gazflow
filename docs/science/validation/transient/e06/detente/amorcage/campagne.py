"""Comparer l’amorce R21 à une quadrature indépendante de la loi de gaz directe."""

from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys
import traceback

import CoolProp as cp
import numpy as np

HERE = Path(__file__).resolve().parent
import amorce

etude, lois = amorce.etude, amorce.lois

CIBLES = (0.010, 0.050, 0.100, 0.171)
MAILLES = (512, 1024, 2048)
AMORCE = 32
EU = etude.eu
P0 = EU.P0


class Onde:
    """Quadrature de Simpson sur une subdivision en pression, puis inversion en rayon."""

    def __init__(self, law, panels, order):
        gas = cp.AbstractState(law, 'Nitrogen')
        gas.update(cp.PT_INPUTS, P0, 283.15)
        entropy = gas.smass()

        def state(pressure):
            gas.update(cp.PSmass_INPUTS, pressure, entropy)
            return gas.rhomass(), gas.speed_sound(), gas.umass()

        pressures = np.linspace(P0/4, P0, 2*panels+1)
        rho, sound, int_energy = np.array([state(p) for p in pressures]).T
        integrand = 1/(rho*sound)
        panel_width = pressures[2]-pressures[0]
        panel_integrals = panel_width/6*(integrand[:-2:2]+4*integrand[1::2]+integrand[2::2])
        velocity = np.r_[-np.cumsum(panel_integrals[::-1])[::-1], 0.]
        ray = sound[::2]+velocity
        assert np.all(np.diff(ray) > 0) and ray[0] < 0 < ray[-1]
        self.sonic_p = float(np.interp(0., ray, pressures[::2]))
        sonic_rho, sonic_c, sonic_e = state(self.sonic_p)
        self.c0 = float(ray[-1])
        assert EU.END*self.c0 < EU.L
        self.sonic_flux = np.array([
            -sonic_rho*sonic_c,
            sonic_rho*sonic_c**2+self.sonic_p,
            -sonic_c*(sonic_rho*(sonic_e+sonic_c**2/2)+self.sonic_p),
        ])
        self.boundary = EU.AREA*(self.sonic_flux-[0, P0, 0])
        self.ray = ray
        self.pressures = pressures[::2]
        self.conserved = np.array([
            rho[::2], rho[::2]*velocity, rho[::2]*(int_energy[::2]+velocity**2/2),
        ])
        self.nodes, self.weights = np.polynomial.legendre.leggauss(order)
        self.law = law

    def profile(self, edges, time):
        widths = np.diff(edges)
        # Tronquer l’intégrale variable à la tête de l’éventail, puis ajouter l’état au repos.
        inside = np.clip(self.c0*time-edges[:-1], 0., widths)
        points = edges[:-1, None]+inside[:, None]*(1+self.nodes)/2
        t = points/time
        state = []
        for conserved in self.conserved:
            avg_inside = np.interp(t, self.ray, conserved) @ (self.weights/2)
            state.append((inside*avg_inside+(widths-inside)*conserved[-1])/widths)
        gas = cp.AbstractState(self.law, 'Nitrogen')
        return np.array([self.pressure(gas, r, m, energy) for r, m, energy in np.array(state).T])

    @staticmethod
    def pressure(gas, rho, momentum, energy):
        gas.update(cp.DmassUmass_INPUTS, rho, energy/rho-0.5*(momentum/rho)**2)
        return gas.p()

    def first_passages(self, positions):
        thresholds = P0-1e5*np.array(etude.prev.DROPS)
        times = positions[None, :]/np.interp(thresholds, self.pressures, self.ray)[:, None]
        return np.where(times <= EU.END, times, np.inf)


def schema_profiles(program, tab, snapshots, exact, grids):
    edges = EU.L*(grids/4+0.75*grids**2)
    width = np.diff(edges)
    coarse, fine = exact
    rows = []
    for target, (time, state) in zip(CIBLES, snapshots, strict=True):
        assert target-1e-14 <= time <= EU.END+1e-14
        rho, momentum, energy = state.T
        vel = momentum/rho
        internal = energy/rho-0.5*vel**2
        num = lois.evaluate(program, tab, np.column_stack((rho, internal)))[:, 0]
        ref = fine.profile(edges, time)
        check = coarse.profile(edges, time)
        errors = np.abs(num-ref)
        face = lois.call(program, 'sonic', tab, lois.raw(rho[0], vel[0], internal[0]))[-1]
        rows.append(dict(t_cible_s=target, t_s=time, face_pa=face,
                         face_ecart_pa=face-fine.sonic_p, l1_pa=width@errors/EU.L,
                         linf_pa=errors.max(), ref_linf_ecart_pa=np.max(np.abs(ref-check))))
    return rows


def stage_records(times, stage, delay, final_face):
    times_stage = np.column_stack((times[:-1], times[1:])).ravel()
    stages = np.tile([1, 2], len(times)-1)
    steps = np.repeat(np.arange(len(times)-1), 2)
    good = np.isfinite(stage.ravel())
    t = np.r_[times_stage[good], times[-1]]
    s = np.r_[stages[good], 0]
    k = np.r_[steps[good], len(times)-1]
    values = np.r_[stage.ravel()[good], final_face]
    selected = k >= delay
    return t, s, values, selected


def record_min(time, stage, value, selection, scale):
    indexes = np.flatnonzero(selection)
    index = indexes[np.argmin(value[indexes])]
    return dict(p_pa=value[index], t_s=time[index], etage=int(stage[index]), t_c0_sur_dx=time[index]*scale)


def run_case(program, tab, old, positions, refs, law, n, factor, widths):
    print(f'{law} N={n} Darcy={factor:g} largeur={widths} début', file=sys.stderr, flush=True)
    states = lois.initial(law, P0)
    grids = np.arange(n+1)/n
    dx1 = EU.L*(grids[1]/4+0.75*grids[1]**2)
    fine = refs[-1]
    times, pressure, balance, stages, snapshots = amorce.solve(
        program, tab, states, positions, n, factor, widths=widths, snapshots=CIBLES)
    relay_step = balance['start_step']
    assert len(times)-1 == balance['steps'] and stages.shape == (len(times)-1, 2)
    assert bool(relay_step) == bool(widths)
    reference_relay = int(np.ceil(AMORCE*dx1/fine.c0/(times[1]-times[0])))
    if widths:
        assert relay_step == reference_relay
    t, s, p, calculated = stage_records(times, stages, relay_step, balance['final_exit_pa'])
    dt = float(times[1]-times[0])
    # L’état accepté final est conservé séparément, les comparaisons des minima
    # historiques restent entre les étages 1 et 2 employés dans leurs flux.
    minima = dict(
        global_etages=record_min(t, s, p, s > 0, fine.c0/dx1),
        calcule=record_min(t, s, p, calculated & (s > 0), fine.c0/dx1),
        apres_relais_commun=record_min(t, s, p, calculated & (t >= times[reference_relay]) & (s > 0), fine.c0/dx1),
        apres_10_ms=record_min(t, s, p, calculated & (t >= CIBLES[0]) & (s > 0), fine.c0/dx1),
    )
    boundary = np.array([balance['boundary'][unit] for unit in etude.UNITS])
    residual = np.array([balance['residual'][unit] for unit in etude.UNITS])
    assert np.all(np.abs(residual) < 1e-10*np.abs(boundary))
    out = dict(loi=law, cellules=n, darcy=factor, largeur_amorce=widths, dx1_m=dx1,
               relais_s=float(times[relay_step]), relais_commun_s=float(times[reference_relay]),
               pas_s=dt, minima=minima, bilan=balance)
    events = [np.flatnonzero((t == minimum['t_s']) & (s == minimum['etage']))[0]
              for minimum in minima.values()]
    scales = dx1/fine.c0*np.array([1., 2., 4., 8., 16., 32., 64., 128.])
    time_marks = (0.001, 0.002, 0.005, *CIBLES, times[relay_step])
    indexes = np.unique(np.r_[np.arange(min(12, len(t))), events,
                              np.searchsorted(t, scales), np.searchsorted(t, time_marks), len(t)-1])
    out['reperes'] = [dict(t_s=t[i], etage=int(s[i]), p_pa=p[i], numerique=bool(calculated[i]))
                      for i in indexes]
    if not factor:
        out['bilan_frontiere_ecart_exact'] = etude.fields(boundary-EU.END*fine.boundary)
        out['profils'] = schema_profiles(program, tab, snapshots, refs, grids)
        predicted = np.array([EU.first_hits(times, pressure, P0-1e5*drop) for drop in etude.prev.DROPS])
        out['passages_s'] = np.where(np.isfinite(predicted), predicted, np.nan).tolist()
    if not widths:
        assert balance['steps'] == old['steps']
        assert abs(minima['global_etages']['p_pa']-old['min_exit_pa']) < 0.01
        for group in ('initial', 'final', 'boundary', 'wall'):
            for unit in etude.UNITS:
                assert np.isclose(balance[group][unit], old[group][unit], atol=1e-10, rtol=2e-9)
        out['archive_conforme'] = True
    print(f'{law} N={n} Darcy={factor:g} largeur={widths} fin', file=sys.stderr, flush=True)
    return out


def all_arrivals(rows, refs, positions):
    matchups = []
    for first, last in etude_pairs(rows):
        exact = refs[first['loi']][-1].first_passages(positions)
        before = np.array(first.pop('passages_s'))
        after = np.array(last.pop('passages_s'))
        valid = np.isfinite(exact+before+after)
        relay = last['relais_s']
        common = valid & (np.minimum(np.minimum(exact, before), after) >= relay)
        # Les positions passées à la simulation excluent PT201.
        changes = [dict(baisse_bar=etude.prev.DROPS[i], capteur=etude.prev.NAMES[j+1])
                   for i, j in np.argwhere(np.isfinite(before) != np.isfinite(after))]
        by_drop = []
        for i, drop in enumerate(etude.prev.DROPS):
            selected = common[i]
            item = dict(baisse_bar=drop, effectif=int(selected.sum()))
            for key, computed in (('historique', before), ('amorce', after)):
                values = np.abs(computed[i][selected]-exact[i][selected])*1e6
                item[key] = [float(values.mean()), float(values.max())] if len(values) else None
            by_drop.append(item)
        matchups.append(dict(loi=first['loi'], cellules=first['cellules'], effectif=int(common.sum()),
                             changements_censure=changes, par_baisse=by_drop))
    for row in rows:
        row.pop('passages_s', None)
    return matchups


def etude_pairs(rows):
    completed = {(row['loi'], row['cellules'], row['largeur_amorce']): row
                 for row in rows if not row['darcy']}
    for law, meshes in (('HEOS', MAILLES), ('PR', (1024,))):
        keys = [(law, n, w) for n in meshes for w in (0, AMORCE)]
        for key_first, key_last in zip(keys[::2], keys[1::2], strict=True):
            if key_first in completed and key_last in completed:
                yield completed[key_first], completed[key_last]


def main():
    assert cp.__version__ == '8.1.0'
    data, positions, _, _ = etude.inputs()
    assert data['positions_m']['PT201'] == positions[0]
    positions = positions[1:]
    source = lois.HERE/'resultats.json'
    archive = {(c['law'], c['cells'], c['darcy']): c['balance']
               for c in json.loads(source.read_text())['cases'] if c['initial_pa'] == P0}
    cases = [(law, n, 0., widths) for law, meshes in (('HEOS', MAILLES), ('PR', (1024,)))
             for n in meshes for widths in (0, AMORCE)] + [('HEOS', 1024, .010, 0)]
    with ThreadPoolExecutor(max_workers=2) as pool, amorce.executable() as program:
        pending = {law: pool.submit(lambda name: (lois.table(name, lois.FINE),
                   (Onde(name, 8192, 4), Onde(name, 16384, 8))), law) for law in ('HEOS', 'PR')}
        prerequisites = {law: future.result() for law, future in pending.items()}
        tables = {law: item[0] for law, item in prerequisites.items()}
        refs = {law: item[1] for law, item in prerequisites.items()}
        runs = []
        for law, n, factor, widths in cases:
            task = (program, tables[law], archive[law, n, factor], positions,
                    refs[law], law, n, factor, widths)
            runs.append(pool.submit(run_case, *task))
        successful, failed = [], []
        for case, future in zip(cases, runs, strict=True):
            try:
                successful.append(future.result())
            except Exception as error:
                traceback.print_exc()
                failed.append(dict(cas=case, erreur=repr(error)))
        try:
            amorce.solve(program, tables['HEOS'], lois.initial('HEOS', P0), positions,
                         1024, .010, widths=AMORCE, snapshots=CIBLES)
        except ValueError as error:
            friction_guard = str(error)
        else:
            raise AssertionError('Amorçage avec frottement accepté')
    arrivals = all_arrivals(successful, refs, positions)
    report = dict(coolprop=cp.__version__, protocole_sha256=sha256((HERE/'protocole.md').read_bytes()).hexdigest(),
                  archive_sha256=sha256(source.read_bytes()).hexdigest(),
                  banc_sha256={name: sha256((HERE/name).read_bytes()).hexdigest()
                               for name in ('amorce.py', 'eventail.hpp')},
                  ref={law: dict(face_pa=fine.sonic_p, c0_m_s=fine.c0, qa_face_ecart_pa=fine.sonic_p-coarse.sonic_p,
                                 qa_frontieres_ecarts=etude.fields(EU.END*(fine.boundary-coarse.boundary)),
                                 bilan_exact=etude.fields(EU.END*fine.boundary))
                       for law, (coarse, fine) in refs.items()},
                  garde_frottement=friction_guard, trajectoires=successful, echecs=failed, passages=arrivals)
    print(json.dumps(report, allow_nan=False, indent=2))
    return bool(failed)


if __name__ == '__main__':
    sys.exit(main())
