"""Trois hypothèses de paroi sur les 55 couples de l'essai 11."""
from contextlib import contextmanager
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import CoolProp as cp
import numpy as np

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / 'paroi_reelle'
sys.path.insert(0, str(BASE))
from etude import eu, prev, fields, inputs
from lois import FINE, LIMITS, update, table, initial, require, call, raw

PROTOCOL = 'fc1c747ca8756635f6a529d05e7171f0c7bb64cc546a062530eba9f34f5bd7b0'
SOURCE = 'e239c83bf0c13f87c0a3e744d10b935f68cd627ecfe49aae2be672c4bcd2bd57'
REFERENCE = 'f999f34913deb9ae1e68c96f3ae7230fceb737588191a2b1cd32fad0994d1f34'
CASES = [('lisse', 0., 0), ('rugueux', 2.5e-7, 0), ('chauffe', 2.5e-7, 1)]


@contextmanager
def executable():
    source = prev.sealed(BASE/'tube.cpp', SOURCE).decode()
    source = source.replace('struct Tube {', '#include "transfert.hpp"\nstruct Tube {')
    source = source.replace('int sensors = count', 'Exchange law(gas,diameter,dx); int sensors = count')
    source = source.replace('wall[1] += brake(u,dt/2);', 'wall = wall+law.source(u,dt/2,dx,diameter);')
    source = source.replace('emit(max_wave*dt/dx[0]);', 'law.report(); emit(max_wave*dt/dx[0]);')
    source = source.replace('if (mode == "tube")', '''if (mode == "transport") {
        Transport tr(gas);
        int n = count(1,100000);
        for (int i=0; i<n; ++i) {
            double r = read_number(), e = read_number();
            for (double x: tr.at(r,e)) emit(x);
        }
    } else if (mode == "darcy") {
        int n = count(1,100);
        for (int i=0; i<n; ++i) emit(friction(read_number(),0.));
    } else if (mode == "tube")''')
    with TemporaryDirectory() as work:
        exe = Path(work)/'thermique'
        executable_source = exe.with_suffix('.cpp')
        executable_source.write_text(source)
        subprocess.run(['g++', '-std=c++17', '-Wall', '-Wextra', '-Werror', '-O3',
                        '-ffp-contract=off', '-I', str(HERE), str(executable_source), '-o', str(exe)], check=True)
        yield exe


def props(gas, r, e):
    update(gas, r, e)
    return [gas.T(), gas.viscosity(), gas.cpmass(), gas.Prandtl()]


def transport(exe):
    gas = cp.AbstractState('HEOS', 'Nitrogen')
    r = np.linspace(*LIMITS[:2], FINE+1)
    e = np.linspace(*LIMITS[2:], 2*FINE+1)
    tab = np.array([props(gas, rho, energy) for rho in r for energy in e]).tobytes()
    points = [((a+b)/2, (c+d)/2) for a,b in zip(r,r[1:]) for c,d in zip(e,e[1:])]
    direct = np.array([props(gas,*p) for p in points])
    material = table('HEOS', FINE)
    got = call(exe, 'transport', material, tab+raw(len(points))+np.asarray(points).tobytes()).reshape(-1,4)
    gap = np.max(np.abs(got/direct-1),axis=0)
    require(max(gap) < 0.001, 'Erreur de transport au centre des rectangles')
    return material, tab, dict(zip(['T','mu','cp','Pr'], gap.tolist(), strict=True))


def simulate(exe, material, tab, positions, data, n, rough, heat):
    p0 = eu.P0
    args = raw(n, 0, eu.L, eu.D, eu.END, eu.CFL, *initial('HEOS', p0))
    out = call(exe, 'tube', material, args+tab+raw(rough,heat,len(positions),*positions))
    steps = int(out[0])
    t = np.linspace(0,eu.END,steps+1)
    p = out[1:-19].reshape(steps+1,len(positions))
    re, lo, hi, outside, absolute = out[-19:-14]
    first, last, boundary, wall = eu.AREA*out[-12:].reshape(4,3)
    residual = last-first-boundary-wall
    require(np.all(np.abs(residual) < 1e-10*np.abs(boundary)), 'Conservation')
    require(out[-14] <= eu.CFL and abs(p[0,0]/p0-1)<1e-5, 'CFL ou état initial')
    hits = np.array([eu.first_hits(t,p,p0-1e5*drop) for drop in prev.DROPS])
    rows = prev.score(data,hits)
    def maximum(name, drop):
        index = prev.DROPS.index(drop)
        stop = hits[index,0]+(data['source']['window_us'][1] -
               data['observations']['PT201']['levels'][index]['time_us'])*1e-6
        series = p[:,prev.NAMES.index(name)]
        return (p0-min(series[t<=stop].min(),np.interp(stop,t,series)))/1e5
    return dict(cells=n, steps=steps, max_cfl=out[-14], max_re=re, pr_range=[lo,hi] if heat else None,
                outside_pr_j=outside*eu.AREA, absolute_heat_j=absolute*eu.AREA,
                pt212_drop_bar=maximum('PT212',20), pt213_drop_bar=maximum('PT213',15),
                pt213_15bar=rows[33+prev.NAMES.index('PT213')-1], residual=fields(residual),
                boundary=fields(boundary), wall=fields(wall), **prev.summary(rows),
                levels=[dict(drop_bar=d, **prev.summary(rows[i*11:(i+1)*11])) for i,d in enumerate(prev.DROPS)])


def main(exe):
    prev.sealed(HERE/'protocole.md', PROTOCOL)
    ref = json.loads(prev.sealed(BASE/'resultats.json', REFERENCE))
    data, positions, *_ = inputs()
    material, tab, errors = transport(exe)
    print(errors, file=sys.stderr, flush=True)
    results = {}
    for name,rough,heat in CASES:
        results[name] = []
        for n in prev.GRIDS:
            base, = (r for r in ref['cases'] if r['initial_pa']==eu.P0 and r['law']=='HEOS'
                     and r['cells']==n and r['darcy']==0.01)
            r = simulate(exe,material,tab,positions,data,n,rough,heat)
            r['passes'] = (r['counts']==dict(paired=42,both_censored=13)
                           and all(r[k]<base[k] for k in ('paired_mae_us','clipped_mae_us')))
            print(name,n,r['counts'],r['paired_mae_us'],r['pt213_drop_bar'],file=sys.stderr,flush=True)
            results[name].append(r)
    return prev.clean(dict(protocol_sha256=PROTOCOL, source_sha256=SOURCE, reference_sha256=REFERENCE,
                           coolprop=cp.__version__, midpoint_relative_error=errors, results=results))


if __name__ == '__main__':
    with executable() as program:
        print(json.dumps(main(program),indent=2,allow_nan=False))
