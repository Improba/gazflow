"""Diagnostic hors recette. Seule cette couche de lecture connaît les références."""
import json
import math
from pathlib import Path
import sys
from transport import Pipe, run

# Le banc historique charge le module transport déjà sélectionné par ce script.
ONDES = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ONDES))
sys.path.insert(0, str(ONDES.parent/'r03-web'))
import check as bench
import experiment

C = bench.C


def study(n, dt, threshold, close, ref, reference_info, solver=run):
    action,samples = solver(C,n,dt,threshold)
    times = [s.t for s in samples]
    bench.grid(times,dt,action or bench.H)
    bench.need(close==(action is not None),'commande')
    common,ac,mo = {},{},{}
    previous_t, previous_q, previous_mass = 0., 0., bench.M0
    trap,edge,drift,zero,rel = 0.,0.,0.,0.,0.
    pressures = [(s.t,s.outlet_pa) for s in samples]
    stop = action or bench.H
    kept = next(s.mass for s in samples if s.t==stop)
    for s in samples:
        bench.need(all(map(math.isfinite, (s.t, s.inlet_pa, s.outlet_pa, s.flow, s.mass,
                                            s.inlet_kg, s.defect_kg, s.local_defect_kg,
                                            s.outlet_kg))), 'état non fini')
        t = s.t
        h = t-previous_t
        bench.need(h>0 and s.mass>0, 'pas ou stock')
        balance = s.mass-previous_mass-s.inlet_kg+s.outlet_kg
        bench.need(abs(balance)<=C['step_relative_mass']*s.mass, 'flux intégrés')
        bench.need(abs(s.outlet_kg/h)<C['closed_flow_kg_s'], 'débit aval')
        rp,neighbors = bench.reference_pressure(t,ref,stop)
        if neighbors:
            edge = max(edge,*(abs(s.outlet_pa-value) for value in neighbors))
        for out,oracle,p in [(mo,ref.__getitem__,rp),(ac,bench.acoustic,bench.acoustic(t)[0])]:
            target = p,oracle(t)[1] if t<=stop else 0.,oracle(min(t,stop))[2]
            errors = bench.metric((s.outlet_pa,s.flow,s.mass),target)
            bench.update(out,errors,t)
            if out is mo and t%C['comparison_interval_s']==0 and t<=6.5:
                bench.update(common,errors,t)
        if t<=stop:
            bench.need(s.flow<0 and abs(s.inlet_pa-(bench.P-bench.ramp(t)[0]))<=.01,'port')
            trap = max(trap,abs((t-previous_t)*.5*(s.flow+previous_q)-s.inlet_kg))
        else:
            drift = max(drift,abs(s.mass-kept))
            zero = max(zero, abs(s.flow), abs(s.inlet_kg/h))
        rel = max(rel,abs(s.defect_kg)/s.mass)
        previous_q, previous_t, previous_mass = s.flow, t, s.mass
    final = math.fsum(s.defect_kg for s in samples)/samples[-1].mass
    bench.need(all(target[key]['absolute']<=limit for target in (mo,ac)
                   for key,limit in bench.LIMITS.items()),'écart ponctuel')
    bench.need(edge<=bench.LIMITS['pressure_pa'],'voisins de référence')
    bench.need(rel<=C['step_relative_mass'] and abs(final)<=C['final_relative_mass'],'bilan')
    bench.need(drift<=C['retained_kg'] and zero<C['closed_flow_kg_s'],'fermeture')
    margin = min(p for t,p in pressures)-C['minimum_pa']
    arrival = bench.crossing(pressures,bench.P-100)
    bench.need(margin<0 and arrival is not None,'borne et repère')
    out = dict(action_s=action,steps=len(samples),acoustic=ac,dissipative=mo,common=common,
               reference_neighbor_pa=edge,worst_step_relative=rel,signed_final_relative=final,
               worst_cell_kg=max(s.local_defect_kg for s in samples),retained_drift_kg=drift,
               closed_flow_kg_s=zero,signal_100pa_s=arrival,min_margin_pa=margin,
               trapezoid_vs_integral_max_kg=trap,outlet_final_pa=samples[-1].outlet_pa)
    if close:
        bracket = [action-dt,action]
        bench.need(all(bracket[0]<t<bracket[1] for t in
                       [bench.T,*reference_info['trigger_estimate_s']]),'crochet')
        bench.need(all(p>threshold for t,p in pressures if t<action)
                   and dict(pressures)[action]<threshold,'premier franchissement')
        delay = action-bench.T
        retained = abs(kept-bench.acoustic(bench.T)[2])
        bench.need(retained<=bench.LIMITS['stock_kg']+bench.Q*delay,'stock retenu')
        out.update(bracket_s=bracket,delay_s=delay,retained_error_kg=retained)
    return out,samples


def screen(solver=run):
    ref,info = bench.references()
    result = dict(contract_sha256=bench.SHA,reference=info,
                  scope='Prototype volumes finis hors TR-BDF2 et hors recette web',cases={})
    prior = {}
    for n,dt in C['grids']:
        for tag in ('close','open'):
            name = f'{n}-{tag}'
            close = tag=='close'
            threshold = C['close_below_pa' if close else 'unreachable_below_pa']
            out,samples = study(n,dt,threshold,close,ref,info,solver=solver)
            if close:
                prefix = samples[:round(out['action_s']/dt)]
            else:
                bench.need(prefix==samples[:len(prefix)],'préfixes différents')
            if tag in prior:
                issues = bench.refinement(prior[tag],out,close)
                bench.need(not issues,str(issues))
                ratios = {k:out['common'][k]['absolute']/prior[tag]['common'][k]['absolute']
                          for k in bench.LABELS}
                if close:
                    ratios.update({k:out[k]/prior[tag][k] for k in ('delay_s','retained_error_kg')})
                out['refinement'] = ratios
            prior[tag] = out
            result['cases'][name] = out
    return result


if __name__ == '__main__':
    bench.need(experiment.Pipe is Pipe and
               Path(sys.modules['transport'].__file__).resolve() ==
               Path(__file__).with_name('transport.py').resolve(), 'mauvais solveur')
    results = dict(decale=experiment.experiment(), r03=screen())
    print(json.dumps(results, indent=2, ensure_ascii=False, allow_nan=False))
    sys.exit(1 if results['decale']['failures'] else 0)
