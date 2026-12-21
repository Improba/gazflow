"""Contrôle rétrospectif des baisses de pression sur les onze voies."""
from pathlib import Path
import json
import sys
import numpy as np
from thermique import (HERE, CASES, call, eu, executable, initial, inputs, prev,
                       raw, require, transport)
import etude
import lois
sys.path.insert(0,str(HERE.parent/'trajet'))
import delais

CHECK = '13b2c3eec305703c62b6c65dea0a177142602ace04e2c80906b84faf934e11c0'


def stats(times, errors):
    require(len(times) == len(errors) and bool(len(errors)) and np.isfinite(errors).all(), 'Erreurs invalides')
    index = np.abs(errors).argmax()
    return dict(n=len(times),mae_bar=float(np.mean(abs(errors))),bias_bar=float(np.mean(errors)),
                peak_bar=float(errors[index]),peak_us=int(times[index]),
                beyond=int(np.count_nonzero(np.abs(errors)>1.2)))


def compare(t, p, source, times, values):
    ref = source['observations']
    start = ref['PT201']['levels'][0]['time_us']
    zero = 1e6*eu.first_hits(t,p,eu.P0-2e5)[0]
    offset = zero-start
    ts = np.array(times)
    select = ts>=start
    ts = ts[select]
    model = (ts+offset)*1e-6
    require(0 <= model[0] and model[-1] <= t[-1], 'Fenêtre hors calcul')
    sensors, sums, counts = {}, [0.,0.], [0,0]
    for i,name in enumerate(prev.NAMES[1:],1):
        timeseries = np.asarray(values[name])
        origin = ref[name]['baseline_bar']
        measured = origin-timeseries[select]
        computed = (eu.P0-np.interp(model,t,p[:,i]))/1e5
        errors = computed-measured
        row = dict(full=stats(ts,errors))
        hit = ref[name]['levels'][0]['time_us']
        if hit is not None:
            ix = ts>=hit
            row['arrived'] = stats(ts[ix],errors[ix])
        sensors[name] = row
        for j,key in enumerate(['full','arrived']):
            if key in row:
                counts[j] += row[key]['n']
                sums[j] += row[key]['mae_bar']*row[key]['n']
    return dict(offset_us=offset,counts=counts,full_mae_bar=sums[0]/counts[0],
                arrived_mae_bar=sums[1]/counts[1],sensors=sensors)


def analyse(path):
    prev.sealed(HERE/'controle.md',CHECK)
    data, positions, *_ = inputs()
    meta, coords, times, values = delais.extract(path)
    require(meta['hashes']==data['source']['hashes'] and coords==data['positions_m'], 'Métrologie différente')
    for key in prev.NAMES:
        recomputed = delais.crossings(times,values[key])
        require(recomputed['baseline_bar']==data['observations'][key]['baseline_bar'] and
                recomputed['levels'][0]['time_us']==data['observations'][key]['levels'][0]['time_us'],
                'Chronologie différente')
    results = {}
    with executable() as exe, lois.executable() as base:
        material, tab, _ = transport(exe)
        rest = initial('HEOS',eu.P0)
        for n in prev.GRIDS[-2:]:
            t,p,_ = etude.solve(base,material,rest,positions,n,0.010)
            records = {'constant': compare(t,p,data,times,values)}
            for name,rough,heat in CASES[1:]:
                args = raw(n,0,eu.L,eu.D,eu.END,eu.CFL,*rest)
                out = call(exe,'tube',material,args+tab+raw(rough,heat,len(positions),*positions))
                steps = int(out[0])
                t = np.linspace(0,eu.END,steps+1)
                p = out[1:-19].reshape(steps+1,len(positions))
                records[name] = compare(t,p,data,times,values)
            print(n,{k:r['arrived_mae_bar'] for k,r in records.items()},file=sys.stderr,flush=True)
            results[str(n)] = records
    return prev.clean(dict(protocol_sha256=CHECK,book_sha256=meta['hashes']['sha256'],results=results))


if __name__ == '__main__':
    print(json.dumps(analyse(Path(sys.argv[1])),indent=2,allow_nan=False))
