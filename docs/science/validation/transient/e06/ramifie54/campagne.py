"""Rejeu des témoins, bilans et comparaisons de grille de ramifie54."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
from statistics import mean
import sys

from simuler import HERE, L, TABLES, executable, load, material, require, sealed, side, simulate

PLAN = "c90b364c2c0e1a9919408cfcd876ed4ff12f4a2e5de549681cad621d4797edea"
CHANGE = "4a501fa9c9d5b128d24260ca621fa109f18b4ea97ef86d00b196f8f9194f7f06"
OBS = "d5fa46fbf492c509a5d94f2fdee137d4bd00afd7e20b9ccac69169c24589861a"
GRIDS = (128,256,512)
CASES = [(n,m) for n in GRIDS for m in (0,16)] + [(512,8),(512,32)]


def score(frames, channels):
    """Erreurs de baisse en bar. Classement par la réflexion idéale de tube49."""
    errors, after = [], []
    for i, sample in enumerate(frames[70:],70):
        t = 1.728*i/120
        front = L*(6*t**(2/3)-5*t)
        for p, ch in zip(sample["sensors_pa"], channels, strict=True):
            diff = (51.3-p/1e5)-ch["drops_bar"]["0"][i-70]
            errors.append(diff)
            if ch["distance_m"] >= front:
                after.append(diff)
    require(len(errors)==816 and len(after)==189, "Classement du retour")
    return dict(mae_bar=mean(map(abs,errors)), after_mae_bar=mean(map(abs,after)),
                peak_abs_bar=max(map(abs,errors)), bias_bar=mean(errors))


def compare(a, b):
    pairs = list(zip(a["frames"], b["frames"], strict=True))
    require(len(pairs)==121 and all(i["time_s"] == j["time_s"] for i,j in pairs), "Horloge")
    def metrics(values):
        return dict(mae=mean(values), peak=max(values))
    return dict(lip_pa=metrics([abs(i["lip_pa"]-j["lip_pa"]) for i,j in pairs]),
                closed_pa=metrics([abs(p-q) for i,j in pairs for p,q in
                                   zip(i["closed_pa"], j["closed_pa"], strict=True)]),
                outlet_kg_s=metrics([abs(i["outlet_kg_s"]-j["outlet_kg_s"]) for i,j in pairs]),
                released_kg=abs(a["frames"][-1]["released_kg"]-b["frames"][-1]["released_kg"]))


def campaign(folder):
    sealed(HERE/"protocole.md", PLAN)
    sealed(HERE/"complement.md", CHANGE)
    observed = sealed(HERE.parent/"tube49"/"mesures"/"mesures.json", OBS)
    channels = list(json.loads(observed)["channels"].values())
    case = load(HERE/"methane.json")
    with executable() as exe, ThreadPoolExecutor(max_workers=2) as pool:
        tables = {name: material(exe, folder, name) for name in TABLES}
        n2 = tables["Nitrogen"]
        ch4 = tables["Methane"]
        def witness(n):
            line = dict(case["left"], sensors_m=[ch["distance_m"] for ch in channels])
            settings = dict(case, gas="Nitrogen", left=line, cells_per_l=n)
            steel = side(exe,n2,settings,line)
            free = side(exe,n2,dict(settings,wall="free",layers=0,duration_s=.1),line)
            err = free["frames"][-1]["released_kg"] - .1*n2[2]["sonic_reference_kg_s"]
            return dict(n=n, **score(steel["frames"],channels), free_error_kg=err,
                        max_cfl=max(steel["max_cfl"],free["max_cfl"]),
                        max_relative_residual=max(steel["max_relative_residual"],free["max_relative_residual"]))

        def methane(pair):
            n,m = pair
            settings = dict(case, cells_per_l=n, layers=m,wall="steel" if m else "adiabatic")
            result = simulate(exe,ch4,settings)
            print(n,m,*(round(result[s]["frames"][-1]["released_kg"],6) for s in ("left","right")),
                  file=sys.stderr,flush=True)
            return result

        witnesses = list(pool.map(witness,GRIDS))
        data = dict(zip(CASES,pool.map(methane,CASES),strict=True))
        def shortened(n):
            line = dict(case["right"], branches=[])
            run = side(exe, ch4, dict(case, cells_per_l=n), line)
            return dict(n=n, final=run["frames"][-1], initial_kg=run["pipes"][0]["initial"][0],
                        max_cfl=run["max_cfl"], max_relative_residual=run["max_relative_residual"])
        short = list(pool.map(shortened,GRIDS))
        symmetric = simulate(exe,ch4,dict(case,cells_per_l=128,right=case["left"]))
        require(symmetric["left"] == symmetric["right"] == data[128,16]["left"], "Indépendance")
    grids = []
    for coarse,fine in [((128,m),(256,m)) for m in (0,16)] + [((256,m),(512,m)) for m in (0,16)] + [
            ((512,8),(512,16)), ((512,16),(512,32))]:
        gaps = {s: compare(data[coarse][s],data[fine][s]) for s in ("left","right")}
        grids.append(dict(coarse=coarse,fine=fine,**gaps))
    summary = []
    for (n,m), row in data.items():
        trial = dict(n=n,layers=m)
        for name in ("left","right"):
            trace = deepcopy(row[name])
            f = trace.pop("frames")
            trace["final"] = f[-1]
            trace["heat_j"] = sum(pipe["wall"][2] for pipe in trace["pipes"])
            trial[name] = trace
        summary.append(trial)
    return dict(protocol_sha256=PLAN, change_sha256=CHANGE, observations_sha256=OBS,
                scenario=case, properties={k: t[2] for k,t in tables.items()},
                witnesses=witnesses, shortened=short, cases=summary, convergence=grids)


if __name__ == "__main__":
    print(json.dumps(campaign(Path(sys.argv[1])),indent=2,allow_nan=False))
