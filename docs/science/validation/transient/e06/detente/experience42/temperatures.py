"""Prolonge la sortie du calcul thermique R21 vers les thermocouples réservés."""

import argparse
from contextlib import contextmanager
from itertools import islice
import json
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile

import numpy as np

HERE = Path(__file__).resolve().parent
THERMAL = HERE.parent / "thermique40"
sys.path.insert(0, str(THERMAL))

from thermique import call, eu, executable, initial, inputs, prev, raw, require, transport
from courbes import delais

PROTOCOL = "004912491058e5c3c66b5ce6e11ca932cd31fef3e5ecb21736b57c3867f9f9c2"
CASES = {"darcy": (0.010, 0), "adiabatique": (0., 0),
         "paroi_imposee": (0., 1), "paroi_finie": (0., 2)}
ARCHIVED = {"courbes": "7e02394030479e9f358f3f5d6d8b80d6cb17a41f10bdbb0a9bd1399c6d17ac76",
            "acier": "fafff04b72fd99c247b2b27d88354cf6245133b9d4b5801fbf2dbbed04320d81"}
HEADERS = {"transfert": "413b7f2bfe2c349decd7f9a8cf25326884352516f3c6f8ed3580c34570895caa",
           "acier": "c6d7d774d257ed16fd6998a1862460989641b06a39f81bbab3efb6c2258be9f0"}
REACTION_MS = (0, 10, 30)
WALL_NAMES = tuple(f"TT{i}" for i in range(219, 230))
FIRST, LAST = 1000, 170_000


def observations(path):
    audit = delais.audit
    hashes = audit.sealed_hashes(path)
    with ZipFile(path) as book:
        layout, strings = audit.workbook_layout(book)
        info = dict(audit.read_rows(book, layout["Overview"], strings))
        spec = dict(audit.read_rows(book, layout["Specifications"], strings))
        clocks, locations, _ = audit.specifications(spec, info)
        names = {name: "tTT" for name in clocks["tTT"]}
        require(len(names) == 23 and all(clocks["t" + key] == [key] for key in WALL_NAMES),
                "Voies thermiques inattendues")
        names.update({name: "t" + name for name in WALL_NAMES})
        rows = audit.read_rows(book, layout["Data"], strings)
        headers = dict(islice(rows, 3))
        cols = audit.bind_columns(headers[1], headers[3], clocks)
        points = {name: [] for name in names}
        # Les horloges de paroi et de gaz occupent des colonnes indépendantes.
        # L'arrêt sur tPT laisserait de côté les voies de paroi stockées plus tôt.
        complete = set()
        for _, row in rows:
            for name, clock in names.items():
                if cols[clock] in row:
                    t = audit.time_us(row[cols[clock]])
                    if -45_000 <= t <= LAST:
                        points[name].append((t, row[cols[name]]))
                    if t > LAST:
                        complete.add(name)
            if len(complete) == len(names):
                break
        require(complete == names.keys(), "Fin de fenêtre absente")
    positions = {name: locations[name]["actual_10_c_m"] for name in names}
    return hashes, positions, {name: np.array(samples) for name, samples in points.items()}


def replace_once(source, old, new, count=1):
    require(source.count(old) == count, "Gabarit source du banc thermique différent")
    return source.replace(old, new)


@contextmanager
def thermometer():
    for name, digest in HEADERS.items():
        prev.sealed(THERMAL / f"{name}.hpp", digest)
    with executable() as original:
        source_path = original.with_suffix(".cpp")
        source = source_path.read_text()
        source = replace_once(
            source,
            "for (auto [j,t]: locations) emit((1-t)*p(j-1)+t*p(j));",
            """for (auto [j,t]: locations) {
                emit((1-t)*p(j-1)+t*p(j));
                const auto [rl,vl,el] = primitive(u[j-1],gas);
                const auto [rr,vr,er] = primitive(u[j],gas);
                emit((1-t)*law.table.at(rl,el)[0]+t*law.table.at(rr,er)[0]);
                const Steel& steel = law.steel;
                if (steel.m) {
                    const int inner = (j-1)*steel.m;
                    const int outer = inner+steel.m-1;
                    for (int i: {inner,outer})
                        emit((1-t)*steel.theta[i]+t*steel.theta[i+steel.m]);
                }
            }""")
        source = replace_once(
            source, "wall = wall+law.source(u,dt/2,dx,diameter);",
            """if (f) wall[1] += brake(u,dt/2);
            else wall = wall+law.source(u,dt/2,dx,diameter);""", count=2)
        source_path.write_text(source)
        target = original.parent / "temperatures"
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror", "-O3",
                        "-ffp-contract=off", "-I", str(THERMAL), str(source_path),
                        "-o", str(target)], check=True)
        yield target


def sensor_response(t, signal, lag_s):
    """Réponse exacte à un signal interpolé linéairement entre pas."""
    if lag_s == 0:
        return signal
    dt = t[1] - t[0]
    gain = -np.expm1(-dt / lag_s)
    slope_gain = 1 - lag_s * gain / dt
    result = np.empty_like(signal)
    result[0] = signal[0]
    for i in range(1, len(t)):
        result[i] = ((1-gain)*result[i-1] + gain*signal[i-1]
                     + slope_gain*(signal[i]-signal[i-1]))
    return result


def compare(samples, t, signals, offset, arrival=None):
    raw_t, measured = samples.T
    require(np.all(np.diff(raw_t) > 0), "Horloge non strictement croissante")
    baseline = measured[(raw_t >= -45_000) & (raw_t <= -5000)]
    relevant = (raw_t >= FIRST) & (raw_t <= LAST)
    require(baseline.size >= 3 and np.count_nonzero(relevant) >= 3, "Chronique trop courte")
    observed = measured[relevant] - np.median(baseline)
    date = raw_t[relevant]
    model_date = (date + offset) * 1e-6
    require(t[0] <= model_date[0] and model_date[-1] <= t[-1], "Chronique hors calcul")
    masks = {"total": np.ones(len(date), dtype=bool)}
    if arrival is not None:
        masks["apres_arrivee"] = date >= arrival
    report = {}
    for key, trace in signals.items():
        prediction = np.interp(model_date, t, trace - trace[0])
        report[key] = {}
        for window, mask in masks.items():
            error = prediction[mask] - observed[mask]
            if error.size:
                peak = np.argmax(abs(error))
                report[key][window] = dict(
                    samples=int(error.size), bias_k=float(np.mean(error)),
                    mae_k=float(np.mean(abs(error))), peak_signed_k=float(error[peak]),
                    peak_us=int(date[mask][peak]), baseline_span_k=float(np.ptp(baseline)),
                    measure_min_k=float(min(observed[mask])), measure_max_k=float(max(observed[mask])),
                    model_min_k=float(min(prediction[mask])), model_max_k=float(max(prediction[mask])))
    return report


def run_case(exe, material, tab, cells, layers, factor, heat, positions):
    args = raw(cells, factor, eu.L, eu.D, eu.END, eu.CFL, *initial("HEOS", eu.P0))
    pack = raw(2.5e-7, heat, layers) if heat == 2 else raw(2.5e-7, heat)
    out = call(exe, "tube", material, args + tab + pack + raw(len(positions), *positions))
    steps = int(out[0])
    t = np.linspace(0, eu.END, steps+1)
    count = 4 if heat == 2 else 2
    trailer = 22 if heat == 2 else 19
    traces = out[1:-trailer].reshape(steps+1, len(positions), count)
    first, last, boundary, wall = eu.AREA*out[-12:].reshape(4, 3)
    residual = last-first-boundary-wall
    require(np.all(abs(residual) < 1e-10*abs(boundary)) and out[-14] <= eu.CFL, "Bilan ou CFL")
    joint = None
    if heat == 2:
        joint = last[2]-first[2]-boundary[2]+out[-22]*eu.AREA
        require(wall[2] > 0 and abs(joint) < 1e-9*wall[2], "Bilan couplé")
    return t, traces, dict(heat_j=wall[2], joint_error_j=joint,
                           gas_residual=residual.tolist(), max_cfl=out[-14])


def compare_case(t, traces, offset, pressure, channels, stations, samples, heat):
    gas, wall = {}, {}
    for name, position in channels.items():
        i = stations.index(position)
        if name in WALL_NAMES:
            if heat == 2:
                wall[name] = compare(samples[name], t, dict(interne=traces[:, i, 2],
                                                            externe=traces[:, i, 3]), offset)
            continue
        pressure_at_station = pressure.get("P" + name[1:])
        hit = pressure_at_station["levels"][0]["time_us"] if pressure_at_station else None
        temp = traces[:, i, 1]
        signals = {str(lag): sensor_response(t, temp, lag*0.001) for lag in REACTION_MS}
        gas[name] = compare(samples[name], t, signals, offset, hit)
    averages = {}
    for lag in map(str, REACTION_MS):
        averages[lag] = {}
        for window in ("total", "apres_arrivee"):
            stats = [sensor[lag][window] for sensor in gas.values() if window in sensor[lag]]
            n = sum(row["samples"] for row in stats)
            require(n > 0, "Aucune température dans la fenêtre")
            averages[lag][window] = dict(
                samples=n, mae_k=sum(s["samples"]*s["mae_k"] for s in stats)/n,
                bias_k=sum(s["samples"]*s["bias_k"] for s in stats)/n)
    return dict(gas=gas, wall=wall, averages=averages)


def main(path):
    prev.sealed(HERE / "protocole.md", PROTOCOL)
    data, _, *_ = inputs()
    pressure = data["observations"]
    hashes, channels, samples = observations(path)
    require(hashes == data["source"]["hashes"], "Archives incompatibles")
    reference = pressure["PT201"]["levels"][0]["time_us"]
    stations = sorted(set(channels.values()))
    pt201 = stations.index(channels["TT201"])
    spread = {}
    for first in (241, 251, 261, 271):
        wires = [samples[f"TT{index}"] for index in range(first, first+3)]
        require(all(np.array_equal(w[:, 0], wires[0][:, 0]) for w in wires),
                "Horloges du triplet différentes")
        mask = (wires[0][:, 0] >= FIRST) & (wires[0][:, 0] <= LAST)
        spread[str(first)] = float(np.ptp(np.array([w[mask, 1] for w in wires]), axis=0).max())
    archived = {name: json.loads(prev.sealed(THERMAL / f"{name}.json", seal))["results"]
                for name, seal in ARCHIVED.items()}
    offsets = {k: {"darcy": rows["constant"]["offset_us"],
                   "adiabatique": rows["rugueux"]["offset_us"],
                   "paroi_imposee": rows["chauffe"]["offset_us"]}
               for k, rows in archived["courbes"].items()}
    reference_steel = {(r["cells"], r["layers"]): r for r in archived["acier"]}
    results = {}
    with thermometer() as exe:
        material, tab, _ = transport(exe)
        for cells, layers in ((1024, 16), (2048, 32)):
            results[str(cells)] = {}
            for name, (factor, heat) in CASES.items():
                t, traces, checks = run_case(exe, material, tab, cells, layers, factor, heat, stations)
                offset = 1e6*eu.first_hits(t, traces[:, :, 0], eu.P0-2e5)[pt201]-reference
                if heat == 2:
                    steel = reference_steel[cells, layers]
                    expected_offset = steel["curves"]["offset_us"]
                    require(abs(checks["heat_j"]-steel["heat_j"]) < .001, "Chaleur R21 différente")
                else:
                    expected_offset = offsets[str(cells)][name]
                require(abs(offset-expected_offset) < .001, "Origine de pression R21 différente")
                report = compare_case(t, traces, offset, pressure, channels, stations, samples, heat)
                results[str(cells)][name] = dict(offset_us=offset, **checks, **report)
                print(cells, name, report["averages"], file=sys.stderr, flush=True)
    return prev.clean(dict(protocol_sha256=PROTOCOL, source=hashes, positions_m=channels,
                           azimuth_spread_max_k=spread, results=results))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("classeur", type=Path)
    print(json.dumps(main(parser.parse_args().classeur), indent=2, allow_nan=False))
