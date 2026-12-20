"""Reproduce the point comparison with SIMONE plotted by Pambour et al.

The PDF, its curves and the simulation are independent inputs. This tool
neither exports the curves nor feeds them into the numerical model.
"""
import argparse
import csv
from hashlib import sha256
import json
from math import isclose, isfinite
from pathlib import Path
from statistics import fmean
import sys

KEYS = ("p2_bar_abs", "p3_bar_abs", "entry_1_sm3_s",
        "pipe_1_sm3_s", "pipe_2_sm3_s", "pipe_3_sm3_s", "linepack_msm3")
RESOLUTION = dict(zip(KEYS, (.01, .01, .3, .3, .3, .3, .002)))
GRIDS = [(1,180), (1,90), (10,180), (20,180), (20,90)]
LAWS = ("colebrook", "constant_0.012")


def require(ok, label):
    if not ok:
        raise ValueError(label)


def curves(source, article):
    import pymupdf as pdf
    pdf.TOOLS.set_icc(False)  # Keep the source colour space for pure black paths.
    sys.path.insert(0, str(source.resolve()))
    from extract_figure_6 import calibrated_series
    from extract_figures_7_8 import extract_flows
    with pdf.open(article) as doc:
        page = doc[13]
        require('Fig. 6' in page.get_text() and 'Fig. 7' in page.get_text(), "incorrect PDF page")
        paths = page.get_drawings()
        def find(x, top, bottom, color):
            candidates = [p for p in paths if len(p["items"]) == 48
                          and abs(p["rect"].x0-x) < .25 and p["rect"].width > 145
                          and top < p["rect"].y0 < p["rect"].y1 < bottom
                          and p["color"] and all(abs(v-a)<.005 for v,a in zip(p["color"], color, strict=True))
                          and len(p["dashes"].split()) == 7]
            require(len(candidates)==1, "ambiguous or missing curve")
            return candidates[0]
        series = {}
        for label,x in (("p2_bar_abs",112.1),("p3_bar_abs",318.9)):
            readings = calibrated_series(paths, find(x, 81, 225, (1,.502,0)), plot_bottom=240,
                                         upper_value=50, lower_value=47)
            series[label] = [round(v,2) for v in readings]
        stock = calibrated_series(paths, find(319.5, 309, 459, (0,0,0)), plot_bottom=459,
                                  upper_value=4.3, lower_value=4., time_uncertainty_s=2)
        series["linepack_msm3"] = [round(v,3) for v in stock]
        flows = extract_flows(doc)
    rows = list(csv.DictReader((source/'figures-7-8-pambour-simone.csv').open()))
    require(len(rows)==13, "incomplete control CSV")
    for (author, channel), values in flows.items():
        name = channel+"_sm3_s"
        require(all(int(r['time_s'])==j*7200 and float(r[author+'_'+name])==float(f"{values[4*j]:.1f}")
                    for j,r in enumerate(rows)), "reference disagrees with control CSV")
        if author=="simone":
            series[name]=[round(v,1) for v in values]
    require(set(series)==set(KEYS) and all(len(v)==49 for v in series.values()), "reference coverage")
    return series


def summarize(actual, target):
    out={}
    for k in KEYS:
        diffs=[v-y for v,y in zip(actual[k],target[k],strict=True)]
        peak=max(range(49),key=lambda j:abs(diffs[j]))
        out[k]=dict(mean_abs=fmean(map(abs,diffs)),bias=fmean(diffs),maximum=abs(diffs[peak]),
                    at_s=peak*1800,within_reading=sum(abs(v)<=RESOLUTION[k] for v in diffs))
    return out


def check(row, code, case_digest):
    law,n,dt=code
    require((row["friction"],row["segments_per_pipe"],row["dt_s"])==code, "configuration")
    require(row["input_sha256"]==case_digest, "case digest")
    require(row["accepted_steps"]==86400//dt and row["rejected_steps"]==0, "time steps")
    rho=row["rho_std_kg_m3"]
    require(isfinite(rho) and 0<rho<2, "invalid reference density")
    samples=row["samples"]
    require([s["time_s"] for s in samples]==list(range(0,86401,1800)), "time grid")
    require(all(isclose(s["linepack_msm3"],s["linepack_kg"]/rho/1e6,rel_tol=1e-10)
                and s["linepack_kg"]>0 for s in samples), "stock units")
    require(all(isfinite(s[k]) for s in samples for k in KEYS), "nonfinite")
    require(abs(samples[0]["entry_1_sm3_s"]-60)<1e-4, "inlet conversion")
    require(max(abs(s["balance_kg"]) for s in samples)<=row["max_balance_kg"]+1e-9, "mass residual")
    return {k:[s[k] for s in samples] for k in KEYS}


def compare(rows, ref, digest):
    require(len(rows)==len(GRIDS)*len(LAWS), "missing or extra run")
    data={}
    result=[]
    for row in rows:
        key=(row["friction"],row["segments_per_pipe"],row["dt_s"])
        require(key[0] in LAWS and key[1:] in GRIDS and key not in data, "duplicate or unknown grid")
        data[key]=check(row,key,digest)
        result.append(dict(run=key, deviations=summarize(data[key],ref),
                           max_balance_kg=row["max_balance_kg"],rho_std_kg_m3=row["rho_std_kg_m3"]))
    refinement=[]
    for law in LAWS:
        for a,b in [((1,180),(1,90)), ((10,180),(20,180)), ((20,180),(20,90))]:
            refinement.append(dict(friction=law,first=a,second=b,
                                   differences=summarize(data[law,*a],data[law,*b])))
    return dict(graphical_resolution=RESOLUTION,runs=result,refinement=refinement)


if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('source',type=Path)
    cli.add_argument('article',type=Path)
    cli.add_argument('runs',type=Path)
    args=cli.parse_args()
    ref=curves(args.source,args.article)
    digest=sha256((args.source/'reference-input.json').read_bytes()).hexdigest()
    report=compare(list(map(json.loads,args.runs.read_text().splitlines())),ref,digest)
    report["pdf_sha256"]=sha256(args.article.read_bytes()).hexdigest()
    print(json.dumps(report,indent=2,allow_nan=False))
