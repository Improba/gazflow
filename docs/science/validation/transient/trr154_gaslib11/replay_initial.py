#!/usr/bin/env python3
"""Reconstruct the FAU GasLib-11 cut and generate its neutral validation fixture."""

import argparse
from hashlib import sha256
import json
from math import log10, pi, sqrt
from pathlib import Path
import xml.etree.ElementTree as ET


def tag(xml):
    return xml.tag.rsplit("}", 1)[-1]


def child(xml, name):
    return next(field for field in xml if tag(field) == name)


def quantity(xml, name, unit):
    field = child(xml, name)
    assert field.get("unit") == unit, (name, field.attrib)
    return float(field.get("value"))


def read_checked(path, expected):
    raw = Path(path).read_bytes()
    assert sha256(raw).hexdigest() == expected, path
    return ET.fromstring(raw)


def bisect(func, lo, hi):
    fa, fb = func(lo), func(hi)
    assert fa * fb < 0, (fa, fb)
    for _ in range(64):
        mid = (lo + hi) / 2
        fm = func(mid)
        if fm * fa > 0:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def main(args):
    topology = read_checked(
        args.net, "80b97b511e67446d0c4c5a349177702bd1ad17986864b31434f8e2816752b2b4"
    )
    bcd = read_checked(
        args.bcd, "309b61faf5cd3727448ad87549b0d38aa5cc629fff33d901f9b17daf01ba931e"
    )
    oracle = read_checked(
        args.state, "a4ca44941c0db7b9466c5745605f72b75b59559b2cf19c7c98153a46417cac07"
    )
    node_fields = {el.get("id"): el for el in child(topology, "nodes")}
    geometry = []
    observed_p = {
        el.get("id"): quantity(child(el, "nodedata"), "pressure", "bar") * 1e5
        for el in child(oracle, "nodes")
    }
    observed_q = {
        el.get("id"): quantity(child(el, "edgedata"), "massflow", "kg_per_s")
        for el in child(oracle, "edges")
    }
    for el in child(topology, "connections"):
        if tag(el) != "pipe":
            continue
        geometry.append({
            "kind": "pipe", "id": el.get("id"), "from": el.get("from"), "to": el.get("to"),
            "length_m": quantity(el, "length", "km") * 1000,
            "diameter_m": quantity(el, "diameter", "mm") / 1000,
            "roughness_m": quantity(el, "roughness", "mm") / 1000,
        })
    diameter, length, roughness = 0.5, 55000.0, 0.0001
    assert len(geometry) == 8
    for pipe in geometry:
        assert (pipe["diameter_m"], pipe["length_m"], pipe["roughness_m"]) == (
            diameter, length, roughness
        )
    for node in node_fields.values():
        assert quantity(node, "height", "m") == 0
    c = quantity(child(bcd, "metadata"), "speedOfSound", "m_per_s")
    assert c == 340
    entries = [f"entry{i:02}" for i in [1, 2, 3]]
    exits = [f"exit{i:02}" for i in [1, 2, 3]]
    p_entry = {key: observed_p[key] for key in entries}
    demand = {}
    for el in child(bcd, "nodes"):
        key = el.get("id")
        first = child(el, "nodedata")
        assert quantity(first, "time", "s") == 0
        if key in exits:
            demand[key] = -quantity(first, "massflow", "kg_per_s")
    assert sorted(demand) == exits
    d1, d2, d3 = (demand[key] for key in exits)
    minimum1, minimum2 = (quantity(node_fields[key], "pressureMin", "bar") * 1e5 for key in exits[:2])
    darcy = (2 * log10(diameter / roughness) + 1.138) ** -2
    area = pi * diameter**2 / 4
    dx = 5000.0
    cells = int(length / dx)
    coefficient = darcy * c**2 * dx / (2 * diameter * area**2)

    def downstream(p, q):
        for _ in range(cells):
            p = (p + sqrt(p*p - 4*coefficient*q*q)) / 2
        return p

    def upstream(p, q):
        for _ in range(cells):
            p += coefficient * q*q / p
        return p

    p2 = upstream(minimum1, d1)
    q2 = bisect(
        lambda q: downstream(downstream(p_entry["entry02"], q), q) - downstream(p2, d2+d3-q),
        0.0, 40.0,
    )
    p3 = downstream(p_entry["entry02"], q2)
    p4 = downstream(p3, q2)
    p1 = upstream(p2, d1+d2+d3-q2)
    p5 = upstream(minimum2, d2)
    p6 = downstream(p5, d3)
    q1 = bisect(lambda q: downstream(p_entry["entry01"], q) - p_entry["entry03"], 0.0, 40.0)
    reconstructed_p = dict(zip(["N01", "N02", "N03", "N04", "N05", "exit03"], [p1, p2, p3, p4, p5, p6]))
    reconstructed_q = {
        "pipe01_entry01_entry03": q1,
        "pipe02_N01_N02": d1 + d2 + d3 - q2,
        "pipe03_entry02_N03": q2,
        "pipe04_N02_exit01": d1,
        "pipe05_N02_N04": d2 + d3 - q2,
        "pipe06_N03_N04": q2,
        "pipe07_N05_exit02": d2,
        "pipe08_N05_exit03": d3,
    }
    pressure_error = max(abs(value-observed_p[key]) for key, value in reconstructed_p.items())
    flow_error = max(abs(value-observed_q[key]) for key, value in reconstructed_q.items())
    assert pressure_error < 1e-6 and flow_error < 1e-9, (pressure_error, flow_error)
    print(f"ISO4: {pressure_error:.9e} Pa and {flow_error:.9e} kg/s maximum.")

    # For GazFlow the two independently reconstructed compressor discharges are cut boundaries.
    # Their pressures and the supplied entry pressures are excluded from the comparison points.
    pressure_keys = ["N02", "N03", "N04", "exit01", "exit02", "exit03"]
    pressure = {**p_entry, "N01": p1, "N05": p5}
    injection = {**{key: -value for key, value in demand.items()}, "N04": -(d2+d3)}
    def fitted(p, q):
        return sqrt(p*p - 2*coefficient*cells*q*q)

    def fitted_n04_from_n01(q):
        return fitted(fitted(p1, d1+d2+d3-q), d2+d3-q)

    fitted_q2 = bisect(
        lambda q: fitted(fitted(p_entry["entry02"], q), q) - fitted_n04_from_n01(q),
        25.0, 40.0,
    )
    fitted_p2 = fitted(p1, d1+d2+d3-fitted_q2)
    fitted_p = {
        "N02": fitted_p2,
        "N03": fitted(p_entry["entry02"], fitted_q2),
        "N04": fitted_n04_from_n01(fitted_q2),
        "exit01": fitted(fitted_p2, d1),
        "exit02": fitted(p5, d2),
        "exit03": fitted(p5, d3),
    }
    fitted_q = {
        **reconstructed_q,
        "pipe01_entry01_entry03": sqrt(
            (p_entry["entry01"]**2 - p_entry["entry03"]**2) / (2*coefficient*cells)
        ),
        "pipe02_N01_N02": d1 + d2 + d3 - fitted_q2,
        "pipe03_entry02_N03": fitted_q2,
        "pipe05_N02_N04": d2 + d3 - fitted_q2,
        "pipe06_N03_N04": fitted_q2,
    }
    delta_p = max(abs(fitted_p[key] - observed_p[key]) for key in pressure_keys)
    delta_q = max(abs(fitted_q[key] - observed_q[key]) for key in fitted_q)
    print(f"Exact integral vs FAU ISO4: {delta_p:.9f} Pa and {delta_q:.9f} kg/s maximum.")

    case_id = "v4_trr154_gaslib11_initial"
    case = {
        "schema": "validation-case/v1", "id": case_id, "level": "V4", "kind": "steady",
        "input": {
            "network": {
                "nodes": [
                    {"id": key, "kind": "entry" if key in pressure else "exit" if key in exits else "interior",
                     "elevation_m":0.0}
                    for key in node_fields
                ],
                "edges": geometry,
            },
            "boundary_conditions": {"pressure_pa_abs": pressure, "mass_injection_kg_s": injection},
            "gas": {"eos": "ideal", "temperature_k": 289.0, "specific_gas_constant_j_kg_k": 400.0},
            "closure": {"friction_law": "darcy_constant", "darcy_factor": darcy, "convective_momentum": False},
        },
        "comparisons": [
            {"path": f"/nodes/{key}/pressure_pa_abs", "absolute_tolerance": 0.1, "relative_tolerance": 0.0}
            for key in pressure_keys
        ] + [
            {"path": f"/edges/{edge['id']}/mass_flow_kg_s", "absolute_tolerance": 1e-6, "relative_tolerance": 0.0}
            for edge in geometry
        ],
    }
    case_path = args.output / "case.json"
    case_path.write_text(json.dumps(case, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    outputs = {
        "nodes": {key: {"pressure_pa_abs": fitted_p[key]} for key in pressure_keys},
        "edges": {edge["id"]: {"mass_flow_kg_s": fitted_q[edge["id"]]} for edge in geometry},
    }
    metadata = {
        "tool": "Intégrale analytique p² avec entrées TRR154 FAU", "version": "1",
        "generated_on": "2026-12-04",
        "command": "python3 replay_initial.py GASLIB_NET FAU_BCD FAU_STATE OUTPUT",
        "input_sha256": sha256(case_path.read_bytes()).hexdigest(),
    }
    result = {"schema": "validation-output/v1", "case_id": case_id, "provenance": metadata, "results": outputs}
    (args.output / "oracle.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")

    source_values = {
        "description": "Original FAU ISO4 values for the same compared fields, without an acceptance threshold.",
        "nodes": {key: {"pressure_pa_abs": observed_p[key]} for key in pressure_keys},
        "edges": {edge["id"]: {"mass_flow_kg_s": observed_q[edge["id"]]} for edge in geometry},
    }
    (args.output / "observed-iso4.json").write_text(
        json.dumps(source_values, indent=2) + "\n", encoding="utf-8"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("net")
    parser.add_argument("bcd")
    parser.add_argument("state")
    parser.add_argument("output", type=Path)
    main(parser.parse_args())
