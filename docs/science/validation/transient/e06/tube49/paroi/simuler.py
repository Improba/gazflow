"""Rejeu Euler des 51 dates scellées avec les lois de thermique40."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from math import pi

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "mesures"))
from comparer import MEASURES, PLAN, require
from extraire import HORIZON_S, L, NAMES

THERM = HERE.parents[1] / "detente" / "thermique40"
BASE = THERM.parent / "paroi_reelle"
RULES = "680bab23589372dfcdc4835bceb48cc7cecd4841544871ca701acf4fb22e60ed"
DIAMETER = 0.0408
AREA = pi * DIAMETER**2 / 4
CASES = [(n, model, 32 if model == "acier" else 0)
         for n in (512, 1024, 2048) for model in ("libre", "rugueux", "acier")]
CASES += [(2048, "acier", layers) for layers in (8, 16)]


def sealed(path, digest):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == digest, f"Empreinte de {path.name}")
    return data


def observations():
    sealed(HERE / "protocole.md", RULES)
    sealed(HERE.parent / "mesures/protocole.md", PLAN)
    data = json.loads(sealed(HERE.parent / "mesures/mesures.json", MEASURES))
    require(list(data["channels"]) == NAMES, "Capteurs")
    return data["channels"]


def compile_solver(exe):
    sealed(THERM / "acier.hpp", "c6d7d774d257ed16fd6998a1862460989641b06a39f81bbab3efb6c2258be9f0")
    sealed(THERM / "transfert.hpp", "413b7f2bfe2c349decd7f9a8cf25326884352516f3c6f8ed3580c34570895caa")
    source = sealed(BASE / "tube.cpp",
                    "e239c83bf0c13f87c0a3e744d10b935f68cd627ecfe49aae2be672c4bcd2bd57").decode()
    patches = [
        ('struct Tube {', '#include "transfert.hpp"\nstruct Tube {', 1),
        ('int sensors = count', 'bool active = count(0,1); Exchange law(gas,diameter,dx); int sensors = count', 1),
        ('check(end*c0 < length, "réflexion possible");',
         f'check(end <= {HORIZON_S!r}, "hors fenêtre de retour");', 1),
        ('wall[1] += brake(u,dt/2);', 'if (active) wall = wall+law.source(u,dt/2,dx,diameter);', 2),
        ('emit(max_wave*dt/dx[0]);', 'law.report(); emit(max_wave*dt/dx[0]);', 1),
    ]
    for before, after, count in patches:
        require(source.count(before) == count, "Source Euler inattendue")
        source = source.replace(before, after)
    cpp = exe.with_suffix(".cpp")
    cpp.write_text(source)
    subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror", "-O3",
                    "-ffp-contract=off", "-I", str(THERM), str(cpp), "-o", str(exe)], check=True)


def raw(*values):
    import numpy as np
    return np.asarray(values, dtype=np.float64).tobytes()


def solve(exe, tables, positions, case):
    import numpy as np
    n, model, layers = case
    rest, material, transport = tables
    args = raw(n, 0, L, DIAMETER, HORIZON_S, .45) + rest + raw(model != "libre")
    args += transport
    args += raw(2.5e-7, 2, layers) if layers else raw(2.5e-7, 0)
    args += raw(len(positions), *positions)
    data = subprocess.check_output([exe, "tube"], input=material + args)
    out = np.frombuffer(data, dtype=np.float64)
    steps = int(out[0])
    pressure = out[1:-(22 if layers else 19)].reshape(steps+1, len(positions))
    require(np.isfinite(out).all() and pressure.min() > 0 and
            np.max(abs(pressure[0] - 5130000.)) < 1., "Pressions")
    require(out[-14] <= .45 and out[-13] > 1e5, "CFL ou contre-pression")
    start, end, boundary, wall = AREA * out[-12:].reshape(4, 3)
    residual = end - start - boundary - wall
    require(np.all(abs(residual) < 1e-10 * abs(boundary)), "Bilan du gaz")
    summary = dict(cells=n, model=model, layers=layers, steps=steps,
                   max_cfl=out[-14], min_exit_pa=out[-13], max_re=out[-19],
                   initial=start.tolist(), final=end.tolist(), boundary=boundary.tolist(),
                   wall=wall.tolist(), gas_residual=residual.tolist())
    if layers:
        joint = end[2] - start[2] - boundary[2] + AREA * out[-22]
        require(wall[2] > 0 and abs(joint) < 1e-9 * wall[2], "Bilan gaz et acier")
        summary.update(joint_error_j=joint, steel_change_j=AREA*out[-22],
                       min_change_k=out[-21], max_change_k=out[-20],
                       pr_range=out[-18:-16].tolist(), outside_pr_j=AREA*out[-16])
    t = np.linspace(0, HORIZON_S, steps+1)
    dates = HORIZON_S*np.arange(70, 121)/120
    drops = [51.3 - np.interp(dates, t, p)/1e5 for p in pressure.T]
    summary["drops_bar"] = np.asarray(drops).tolist()
    print(case, steps, "pas", round(-boundary[0], 5), "kg", round(wall[2]), "J",
          file=sys.stderr, flush=True)
    return summary


def simulate(path):
    positions = [item["distance_m"] for item in observations().values()]
    data = path.read_bytes()
    split = 16 + 8*(6 + 64*128*16)
    tables = data[:16], data[16:split], data[split:]
    require(len(tables[2]) == 8*65*129*4 and tables[1][:48] == raw(64, 128, 2, 70, 110000, 245000),
            "Dimensions des tables HEOS")
    with TemporaryDirectory() as work, ThreadPoolExecutor(max_workers=2) as pool:
        exe = Path(work) / "euler"
        compile_solver(exe)
        cases = list(pool.map(lambda case: solve(exe, tables, positions, case), CASES))
    return dict(tables_sha256=sha256(data).hexdigest(), cases=cases)


if __name__ == "__main__":
    print(json.dumps(simulate(Path(sys.argv[1])), allow_nan=False))
