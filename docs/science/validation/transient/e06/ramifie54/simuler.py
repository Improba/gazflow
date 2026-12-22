"""Étude expérimentale hors moteur. Coupure franche de deux troncs à piquages, en SI."""
from argparse import ArgumentParser
from contextlib import contextmanager
import hashlib
import json
from math import isfinite, pi
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASE = HERE.parent/"detente"/"paroi_reelle"
THERM = BASE.parent/"thermique40"
L, A = 61.654, pi*.0408**2/4
TABLES = {
    "Methane": "9f52853174006f21e875f3e79db8a720fcab6a1c5f31b5c2b0f97eebac64f3e3",
    "Nitrogen": "f5f12e53aeca1fa0c149b9c92a71ce13f2c476d7e99958bbba301d012f8ae14c",
}
NOTICE = "Expérience numérique E06 hors moteur. Ruptures non qualifiées. Aucune décision d'exploitation."


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sealed(path, digest):
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == digest, f"Empreinte de {path.name}")
    return data


@contextmanager
def executable():
    sealed(THERM/"acier.hpp", "c6d7d774d257ed16fd6998a1862460989641b06a39f81bbab3efb6c2258be9f0")
    sealed(THERM/"transfert.hpp", "413b7f2bfe2c349decd7f9a8cf25326884352516f3c6f8ed3580c34570895caa")
    source = sealed(BASE/"tube.cpp", "e239c83bf0c13f87c0a3e744d10b935f68cd627ecfe49aae2be672c4bcd2bd57")
    with TemporaryDirectory() as work:
        exe = Path(work)/"reseau"
        (exe.parent/"euler.hpp").write_bytes(source.split(b"struct Tube {")[0])
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror", "-pedantic", "-O3",
                        "-ffp-contract=off", "-I", work, "-I", str(THERM),
                        str(HERE/"reseau.cpp"), "-o", str(exe)], check=True)
        yield exe


def keys(obj, names):
    require(type(obj) is dict and obj.keys() == set(names.split()), f"Champs requis {names}")


def number(x, lo, hi):
    require(type(x) in (float, int) and lo <= x <= hi, f"Nombre hors de [{lo}, {hi}]")


def validate(case):
    keys(case, "gas wall layers cells_per_l duration_s left right")
    require(case["gas"] in tuple(TABLES), "Gaz pur inconnu")
    require(case["wall"] in ("free", "adiabatic", "steel"), "Paroi inconnue")
    m = case["layers"]
    require(type(m) is int and m in ((8,16,32) if case["wall"] == "steel" else (0,)), "Couches")
    n = case["cells_per_l"]
    require(type(n) is int and n in (128,256,512,1024), "Résolution")
    number(case["duration_s"], .01, .35)
    for name in ("left", "right"):
        side = case[name]
        keys(side, "length_m branches sensors_m")
        length = side["length_m"]
        number(length, L/4, 2*L)
        branches = side["branches"]
        require(type(branches) is list and len(branches) <= 20, "Branches")
        total = length
        previous = 0.
        for branch in branches:
            keys(branch, "position_m length_m")
            x, y = branch["position_m"], branch["length_m"]
            number(x, previous + 3*L/n, length - 3*L/n)
            number(y, 2., L)
            total += y
            previous = x
        require(total <= 4*L, "Longueur cumulée")
        sensors = side["sensors_m"]
        require(type(sensors) is list and len(sensors) <= 16, "Capteurs")
        for x in sensors:
            number(x, 0., length)
        require(sensors == sorted(set(sensors)), "Capteurs non ordonnés ou répétés")


def load(path):
    def unique(items):
        obj = dict(items)
        require(len(items) == len(obj), "Clé répétée")
        return obj
    require(path.stat().st_size <= 16384, "Scénario trop volumineux")
    case = json.loads(path.read_bytes(), object_pairs_hook=unique)
    validate(case)
    return case


def raw(*values):
    return struct.pack(f"{len(values)}d", *values)


def call(exe, mode, data):
    run = subprocess.run([exe, mode], input=data, capture_output=True, timeout=180)
    require(run.returncode == 0, run.stderr.decode().strip())
    values = struct.unpack(f"{len(run.stdout)//8}d", run.stdout)
    require(all(map(isfinite, values)), "Sortie non finie")
    return values


def material(exe, folder, name):
    blob = sealed(folder/f"{name}.bin", TABLES[name])
    rho, energy, c0, ps, qs = struct.unpack("5d",blob[:40])
    cut = 40 + 8*(6+64*128*16)
    prefix = blob[40:cut] + raw(rho, energy)
    transport = blob[cut:cut+8*65*129*4]
    *errs, lip, flow = call(exe, "check", prefix+blob[cut:])
    require(len(errs) == 6 and abs(lip/ps-1) < 1e-5 and abs(flow/qs-1) < 1e-5, "Sortie sonique")
    meta = dict(sha256=TABLES[name], rho_kg_m3=rho, internal_j_kg=energy, sound_m_s=c0,
                max_relative_errors=dict(zip(("p","c","T","mu","cp","Pr"), errs, strict=True)),
                sonic_reference_pa=ps, sonic_reference_kg_s=A*qs, sonic_pa=lip, sonic_kg_s=A*flow)
    return prefix, transport, meta


def audit(rows, c0):
    """Résidus locaux et globaux, deux axes distincts pour les réactions des tés."""
    peak = 0.
    for i, row in enumerate(rows):
        ref = row["initial"]
        scale = (ref[0], ref[0]*c0, ref[2])
        for j in range(3):
            residual = (row["stock"][j]-ref[j]-row["inlet"][j]+row["end"][j]
                        +row["lateral"][j]-row["wall"][j])
            peak = max(peak, abs(residual)/scale[j])
        peak = max(peak, abs(row["wall"][2]+row["steel_change_j"])/scale[2])
        require(row["end"][0] == row["end"][2] == row["wall"][0] == row["lateral"][1] == 0
                and (i == 0 or row["lateral"] == [0]*3), "Flux interdit")
    mass = sum(r["initial"][0] for r in rows)
    energy = sum(r["initial"][2] for r in rows)
    for j, scale in ((0,mass), (2,energy)):
        ports = rows[0]["lateral"][j] - sum(r["inlet"][j] for r in rows[1:])
        residual = sum(r["stock"][j]-r["initial"][j] for r in rows) - rows[0]["inlet"][j]
        if j == 2:
            residual += sum(r["steel_change_j"] for r in rows)
        peak = max(peak, abs(ports)/scale, abs(residual)/scale)
    # Impulsion du tronc (x) et des bras parallèles (y), sans les confondre.
    for axis in (rows[:1], rows[1:]):
        residual = sum(r["stock"][1]-r["inlet"][1]+r["end"][1]-r["wall"][1] for r in axis)
        peak = max(peak, abs(residual)/(mass*c0))
    require(isfinite(peak) and peak < 1e-9, "Bilan local, raccord ou ensemble")
    return peak


def side(exe, table, case, channel):
    prefix, transport, meta = table
    n, m = case["cells_per_l"], case["layers"]
    arms = channel["branches"]
    pipes = [channel, *arms]
    args = raw(case["wall"] != "free", case["duration_s"], len(arms))
    for i, pipe in enumerate(pipes):
        length = pipe["length_m"]
        args += raw(round(n*length/L), length) + transport + (raw(2.5e-7, 2, m) if m else raw(2.5e-7, 0))
        if i:
            args += raw(pipe["position_m"])
    probes = channel["sensors_m"]
    out = iter(call(exe, "solve", prefix+args+raw(len(probes),*probes)))
    steps = int(next(out))

    def take(k):
        return [next(out) for _ in range(k)]

    frames = []
    for i in range(121):
        p, q, loss = take(3)
        closed, sensors = take(len(pipes)), take(len(probes))
        require(p > 1e5 and q > 0 and min(closed+sensors) > 0 and
                (loss > frames[-1]["released_kg"] if i else loss == 0), "Trajectoire")
        frames.append(dict(time_s=i*case["duration_s"]/120, lip_pa=p, outlet_kg_s=q,
                           released_kg=loss, closed_pa=closed, sensors_pa=sensors))
    cfl, minimum = take(2)
    require(0 < cfl <= .45 and minimum > 1e5, "CFL ou contre-pression")
    rows = []
    for pipe in pipes:
        mass = meta["rho_kg_m3"]*A*pipe["length_m"]
        row = dict(cells=int(next(out)), initial=[mass,0.,mass*meta["internal_j_kg"]])
        for key in ("stock","inlet","end","lateral","wall"):
            row[key] = take(3)
        steel, low, high = take(3) if m else [0.]*3
        re, pr_min, pr_max, outside, absolute = take(5)
        row.update(steel_change_j=A*steel, steel_inner_change_k=[low,high], max_re=re,
                   pr_range=[pr_min,pr_max] if absolute else None, outside_pr_j=A*outside,
                   absolute_heat_j=A*absolute)
        rows.append(row)
    require(next(out, None) is None and frames[-1]["released_kg"] == -rows[0]["inlet"][0], "Trace")
    return dict(steps=steps, max_cfl=cfl, min_stage_lip_pa=minimum,
                max_relative_residual=audit(rows,meta["sound_m_s"]), pipes=rows, frames=frames)


def simulate(exe, table, case):
    validate(case)
    require(table[2]["sha256"] == TABLES[case["gas"]], "Loi incompatible")
    sides = {name: side(exe, table, case, case[name]) for name in ("left","right")}
    return dict(notice=NOTICE, scenario=case, properties=table[2], **sides)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("scenario", type=Path)
    parser.add_argument("tables", type=Path)
    args = parser.parse_args()
    scenario = load(args.scenario)
    with executable() as solver:
        result = simulate(solver, material(solver, args.tables, scenario["gas"]), scenario)
    print(json.dumps(result, indent=2, allow_nan=False))
