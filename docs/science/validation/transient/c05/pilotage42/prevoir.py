"""Reconstituer la proposition B. Modèle linéaire de sélection, sans verdict physique."""
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

import numpy as np
from scipy import sparse
from scipy.optimize import linprog
from scipy.sparse.linalg import splu

from bilan import BASE, check, evaluate, read

HOURS = np.arange(1, 289) / 12


def field(node, key):
    return float(node.find("{*}" + key).get("value"))


def responses(net, document):
    """Sensibilités approximatives autour du point de départ à modes figés."""
    state = document["result"]
    pressure = state["p"]
    index = {name: i for i, name in enumerate(pressure)}
    nodes = {n.get("id"): n for n in net.find("{*}nodes")}
    size = len(index)
    rows, cols, coeff = [], [], []
    capacity = np.zeros(size)

    def add(i, j, value):
        rows.append(i)
        cols.append(j)
        coeff.append(value)

    for edge in net.find("{*}connections"):
        name = edge.get("id")
        mode = state["modes"].get(name, {}).get("mode")
        if (name in document["conditions"]["closed_elements"]
                or mode in ("forced_closed", "automatic_closed")
                or state["stations"].get(name, {}).get("mode") == "stopped"):
            continue
        src, dst = edge.get("from"), edge.get("to")
        i, j = index[src], index[dst]
        q = state["flow"][name]
        g = 2.e6  # Conductance de substitution pour liaison de pression égale.
        if name.startswith("pipe_"):
            rho = np.mean(state["pipe_density"][name])
            volume = np.pi * (field(edge, "diameter") / 2000)**2 * field(edge, "length") * 1000
            dz = field(nodes[src], "height") - field(nodes[dst], "height")
            dp = pressure[src] - pressure[dst] + rho * 9.80665 * dz
            p = (pressure[src] + pressure[dst]) / 2
            # Stockage réparti par moitié aux extrémités, en kg/bar.
            mass_per_bar = rho * volume / p * 1e5 * (1 + 0.12 * p / 5e6)
            capacity[i] += mass_per_bar / 2
            capacity[j] += mass_per_bar / 2
            if abs(dp) > .001 and abs(q) > 1e-6:
                g = min(g, 1e5 * abs(q / dp) / 1.96)
        elif name.startswith("resistor_") and abs(q) < 1e-8:
            continue
        if mode != {"pressure": "regulating"}:
            add(i, i, g)
            add(j, i, -g)
        add(j, j, g)
        add(i, j, -g)

    forcing = np.zeros((size, 3))
    for name, i in index.items():
        if name in document["conditions"]["pressure_pa_abs"] or name in state["floating"]:
            add(i, i, 1.e7)
            if name == "source_11":
                forcing[i, 2] = 1.e7
        forcing[i, 0] = min(0., state["injection"][name]) * .1
        if name == "source_10":
            forcing[i, 1] = 1.
    matrix = sparse.coo_matrix((coeff, (rows, cols)), shape=(size, size)).tocsc()
    factor = splu(matrix + sparse.diags(capacity / 300 + 1.e-7))
    response = np.zeros_like(forcing)
    samples = []
    for t in HOURS:
        # Profil C05 et deux impulsions triangulaires d'amplitude 1 kg/s et 1 bar.
        wave = np.interp(t, np.arange(25), np.sin(np.arange(25) * np.pi / 12))
        impulse = max(0, 1 - abs(t - 1))
        rhs = forcing * [wave, impulse, impulse] + response * (capacity / 300)[:, None]
        response = factor.solve(rhs)
        samples.append(response)
    return index, capacity, np.array(samples)


def actions(net, doc):
    index, capacity, values = responses(net, doc)
    nodes = {n.get("id"): n for n in net.find("{*}nodes")}
    upper = {x["object"]: x["after"] / 1e5 for x in doc["adjustments"]}

    def delay(trace):
        return np.array([np.pad(trace[:288 - 12*i], (i*12, 0)) for i in range(24)]).T

    def columns(data):
        return np.hstack((delay(data[:, 1]) * 20, delay(data[:, 2])))

    mass = np.stack([values[:, :, i] @ capacity for i in range(3)], axis=1) / 1e5
    stock = columns(mass)
    # Variables normalisées par 20 kg/s, 1 bar et 100 t. Valoriser aussi la régularité.
    cost = np.r_[np.zeros(48), np.ones(48), np.ones(48) * 5, 20.]
    basis = np.eye(145)
    curve = np.eye(24)*2 - np.eye(24, k=1) - np.eye(24, k=-1)
    curve[-1, -1] = 1
    lhs, rhs = [], []

    def limit(matrix, bound):
        lhs.extend(matrix)
        rhs.extend(np.broadcast_to(bound, (len(matrix),)))

    for sign in (-1, 1):
        limit(sign * basis[:48] - basis[48:96], 0.)
        for i in (0, 24):
            limit(sign * curve @ basis[i:i+24] - basis[96+i:120+i], 0.)
        limit(sign * stock @ basis[:48], 6 - sign * mass[:, 0])
    limit(basis[96:144] - basis[144], 0.)
    reserve = .20 * np.minimum((HOURS / 3)**2, 1)
    for name in ("sink_677", "sink_309", "sink_643", "sink_653", "sink_654", "sink_648",
                 "sink_264", "sink_313", "sink_310", "sink_324", "sink_299"):
        p = doc["result"]["p"][name] / 1e5
        data = values[:, index[name], :]
        delta = columns(data) @ basis[:48]
        hi = upper.get(name, field(nodes[name], "pressureMax")) - p
        lo = p - field(nodes[name], "pressureMin")
        if hi < 2:
            limit(delta, hi - data[:, 0] - reserve)
        if lo < 2:
            limit(-delta, lo + data[:, 0] - reserve)
    optimum = linprog(cost, np.array(lhs), np.array(rhs), A_eq=[stock[-1] @ basis[:48]],
                      b_eq=[-.2 - mass[-1, 0]], options={"threads": 1},
                      bounds=[(0., 2.2)] * 24 + [(-4., 5.)] * 24 + [(0, None)] * 97)
    check(optimum.success, optimum.message)
    # Marges exploratoires pour la non-linéarité du modèle hydraulique.
    return [{"delta_kg_s": {"source_10": round(float(optimum.x[i]) * 20 * 1.14, 3)},
             "delta_pa": round(float(optimum.x[24+i]) * 1e5 + max(i-20, 0) * 5200)}
            for i in range(24)]


if __name__ == "__main__":
    folder, source = map(Path, sys.argv[1:])
    document = read(source)
    check(document["adjustments"] == read(BASE / "bornes.json"), "limites inattendues")
    check(evaluate(folder, document)["accepted"], "état initial refusé")
    network = ET.parse(folder / "GasLib-4197.net")
    print(json.dumps(actions(network, document), indent=2, allow_nan=False))
