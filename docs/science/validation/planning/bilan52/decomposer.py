"""Audit différentiel de la deuxième journée, au pas réel, en kilogrammes.
Arguments : fichier .net, dossier replan50 du dépôt, répertoires actual de A et B.
"""
from collections import defaultdict
from decimal import Decimal as D, getcontext
from hashlib import sha256
import json
import math
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

if not __debug__:
    raise RuntimeError("Les assertions sont nécessaires")
getcontext().prec = 62
pi = D("3.1415926535897932384626433832795028841971693993751058209749445923078164")
net, docs, a, b = map(Path, sys.argv[1:])
assert sha256(net.read_bytes()).hexdigest() == "f76ba873f7e1ef9ece34aed6b70ca619eb7e7b5f39ea9c29236dfd99544f5bf3"
volumes = {}
volumes64 = {}
for p in ET.parse(net).findall(".//{*}pipe"):
    d, length = p.find("{*}diameter"), p.find("{*}length")
    assert d.attrib["unit"] == "mm" and length.attrib["unit"] == "km"
    volumes[p.attrib["id"]] = pi * (D(d.attrib["value"]) / 2000)**2 * D(length.attrib["value"]) * 1000
    volumes64[p.attrib["id"]] = math.pi * (float(d.attrib["value"]) / 1000)**2 / 4 * (float(length.attrib["value"]) * 1000)
assert len(volumes) == 278


def analyser(log, spec):
    conduites = defaultdict(D)
    heures = defaultdict(D)
    transitions = []
    cells = nodes = solver = exchange = simulation = D(0)
    alt = altflux = theoretical = D(0)
    previous = None
    clock = D(86400)
    digest = sha256()
    with log.open("rb") as f:
        h = json.loads(next(f))
        assert h["offset_s"] == clock and h["archive_sha256"] == spec["archive_sha256"]
        initial = prev = h["pipes"]
        for n in range(spec["steps"]):
            line = next(f)
            digest.update(line)
            row = json.loads(line)
            assert row["event"] == "sample" and row["integrator"] == "implicit_euler"
            t = D(row["time_s"])
            dt = t - clock
            assert 0 < dt <= D("150.000000001")
            clock = t
            end = row["pipes"]
            assert volumes.keys() == prev.keys() == end.keys()
            variation = []
            ports = D(0)
            for key, v in volumes.items():
                a0, a1 = prev[key]
                b0, b1 = end[key]
                change = v/2 * (D(b0["density_kg_m3"]) - D(a0["density_kg_m3"])
                                + D(b1["density_kg_m3"]) - D(a1["density_kg_m3"]))
                flux = dt * (D(b0["mass_flow_kg_s"]) - D(b1["mass_flow_kg_s"]))
                variation.append(0.5 * volumes64[key] * (
                    (b0["density_kg_m3"] - a0["density_kg_m3"]) + (b1["density_kg_m3"] - a1["density_kg_m3"])))
                ports += flux
                conduites[key] += change - flux
                cells += change - flux
            external = dt * (sum(D(q) for q in row["injections"].values()) - D(row["station"]["fuel_kg_s"]))
            exchange += external
            nodes += ports - external
            simulation += D(row["net_kg"])
            defect = D(row["step_error_kg"])
            # Projection à données identiques. La différence des horodatages
            # publiés peut différer du pas interne aux ruptures de grille.
            net64 = float(dt) * math.fsum([*row["injections"].values(), -row["station"]["fuel_kg_s"]])
            altflux += defect + D(row["net_kg"]) - D(net64)
            alt += D(math.fsum(variation) - net64)
            theoretical += D(net64)
            solver += defect
            heures[int((t-86400).next_minus() // 3600)] += defect
            mode = row["modes"]["controlValve_6"]
            if previous is not None and previous != mode:
                transitions.append(dict(fin_s=t-86400, duree_s=dt, defaut_kg=defect))
            previous, prev = mode, end
        assert json.loads(next(f))["event"] == "complete" and not f.read()
    assert clock == 172800 and digest.hexdigest() == spec["samples_sha256"]
    stock = sum(v / 2 * sum(D(x["density_kg_m3"])-D(y["density_kg_m3"])
                            for x,y in zip(end[k],initial[k],strict=True)) for k,v in volumes.items())
    assert abs(sum(conduites.values()) - cells) < D("1e-46")
    assert abs(stock - exchange - cells - nodes) < D("1e-46")
    return dict(pas=spec["steps"], empreinte=digest.hexdigest(), transitions=transitions,
                defaut_pas_de_commutation_kg=sum(r["defaut_kg"] for r in transitions),
                projection_flux_seuls_kg=altflux, projection_flux_stock_kg=alt,
                ecart_flux_projete_kg=theoretical-exchange,
                defaut_solveur_kg=solver, defaut_geometrique_kg=stock-exchange,
                defaut_aux_noeuds_kg=nodes, defaut_en_conduite_kg=cells,
                ecart_flux_exterieur_kg=simulation-exchange,
                ecart_variation_stock_kg=solver+simulation-stock,
                par_heure_de_fin_kg=heures, par_conduite_kg=conduites)


report = {}
for label, folder, file in (("A", a, "rapport"), ("B", b, "diagnostic")):
    proof = json.loads((docs/(file+".json")).read_bytes())
    for plan in ("actual_hold", "actual_quarter"):
        report[label+"_"+plan] = analyser(folder/(plan+".jsonl"), proof["executions"][plan])
print(json.dumps(report, indent=2, default=float))
