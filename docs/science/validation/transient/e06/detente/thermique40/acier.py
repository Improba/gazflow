"""Paroi d’acier isolée, sans ajustement des coefficients après calcul."""
from pathlib import Path
import json
import sys
import numpy as np
from thermique import call, eu, executable, initial, inputs, prev, raw, require, transport, HERE
from courbes import compare, delais

STEEL = 'ebaa7128085f7050b16012b3449b05254b6a021bf508fc95f92c6e9d9009d381'


def main(path):
    prev.sealed(HERE/'paroi.md',STEEL)
    data, positions, *_ = inputs()
    meta, coords, times, values = delais.extract(path)
    require(meta['hashes']==data['source']['hashes'] and coords==data['positions_m'], 'Métrologie différente')
    results = []
    with executable() as exe:
        material, tab, _ = transport(exe)
        for n,m in [(1024,8),(1024,16),(2048,16),(2048,32)]:
            args = raw(n,0,eu.L,eu.D,eu.END,eu.CFL,*initial('HEOS',eu.P0))
            out = call(exe,'tube',material,args+tab+raw(2.5e-7,2,m,len(positions),*positions))
            steps = int(out[0])
            t = np.linspace(0,eu.END,steps+1)
            p = out[1:-22].reshape(steps+1,len(positions))
            first,last,boundary,wall = eu.AREA*out[-12:].reshape(4,3)
            residual = last-first-boundary-wall
            heat = wall[2]
            joint = last[2]-first[2]-boundary[2]+out[-22]*eu.AREA
            require(heat>0 and abs(joint)<1e-9*heat and out[-14]<=eu.CFL and
                    np.all(abs(residual)<1e-10*abs(boundary)), 'Conservation ou CFL')
            curves = compare(t,p,data,times,values)
            hits = np.array([eu.first_hits(t,p,eu.P0-1e5*drop) for drop in prev.DROPS])
            levels = prev.summary(prev.score(data,hits))
            results.append(dict(cells=n,layers=m,heat_j=heat,joint_error_j=joint,
                                gas_residual=residual.tolist(),min_change_k=out[-21],max_change_k=out[-20],
                                pr_range=out[-18:-16].tolist(),outside_pr_j=out[-16]*eu.AREA,
                                max_cfl=out[-14],curves=curves,**levels))
            print(n,m,heat,joint,levels['counts'],curves['arrived_mae_bar'],file=sys.stderr,flush=True)
    return prev.clean(dict(protocol_sha256=STEEL,results=results))


if __name__ == '__main__':
    print(json.dumps(main(Path(sys.argv[1])),indent=2,allow_nan=False))
