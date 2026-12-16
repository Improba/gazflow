"""Référence indépendante B05 : volumes finis décalés et intégration implicite Radau."""

import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
from time import perf_counter

import numpy as np
import scipy
from scipy.integrate import solve_ivp
from scipy.optimize import root
from scipy.sparse import bmat, coo_matrix, csr_matrix, diags


PRESSURE_SCALE = 1e6
FLOW_SCALE = 100.0
STOCK_SCALE = 1e6


def steady_squared(case, boundary_index=0):
    """Résout exactement la loi stationnaire en p² par conduite, sans utiliser GazFlow."""
    nodes = [node["id"] for node in case["network"]["nodes"]]
    pipes = case["network"]["edges"]
    indices = {node: i for i, node in enumerate(nodes)}
    left, right = (np.array([indices[pipe[side]] for pipe in pipes]) for side in ("from", "to"))
    fixed = np.array([indices[node] for node in case["pressure_pa_abs"]])
    free = np.setdiff1d(np.arange(len(nodes)), fixed)
    aggregation = incidence(left, right, len(nodes)).toarray()
    h = aggregation.T[:, free]
    inlet = np.zeros(len(nodes))
    for node, knots in case["flow_kg_s"].items():
        inlet[indices[node]] = knots[boundary_index] / FLOW_SCALE
    c_sq = case["contract"]["isothermal_sound_m_s"] ** 2
    measured = case.get("seed_pressure_pa_abs", case["source_pressure_pa_abs"])
    pressure = np.array([measured[node] / PRESSURE_SCALE for node in nodes]) ** 2
    pressure[fixed] = (np.array(list(case["pressure_pa_abs"].values())) / PRESSURE_SCALE) ** 2
    resistance = np.array([
        case["darcy"][pipe["id"]] * c_sq * pipe["length_m"]
        / (pipe["diameter_m"] * (math.pi * pipe["diameter_m"] ** 2 / 4) ** 2)
        * (FLOW_SCALE / PRESSURE_SCALE) ** 2
        for pipe in pipes
    ])
    guess = np.r_[pressure[free], [case["seed_flow_kg_s"][pipe["id"]] / FLOW_SCALE for pipe in pipes]]

    def residual(x):
        pressure[free] = x[:len(free)]
        q = x[len(free):]
        return np.r_[aggregation[free] @ q + inlet[free],
                     pressure[left] - pressure[right] - resistance * q * np.abs(q)]

    def jac(x):
        q = x[len(free):]
        return np.block([[np.zeros((len(free), len(free))), aggregation[free]],
                         [-h, np.diag(-2 * resistance * np.abs(q))]])

    solution = root(residual, guess, jac=jac, tol=1e-11)
    error = np.max(np.abs(residual(solution.x)))
    if error > 1e-10 or not np.isfinite(error):
        raise ValueError(f"Équilibre indépendant non résolu (résidu {error:.6g}) : {solution.message}")
    return pressure * PRESSURE_SCALE**2, solution.x[len(free):] * FLOW_SCALE


def incidence(left, right, nodes):
    edges = np.arange(len(left))
    return coo_matrix(
        (np.r_[-np.ones(len(left)), np.ones(len(left))], (np.r_[left, right], np.r_[edges, edges])),
        shape=(nodes, len(left)),
    ).tocsr()


class Volumes:
    """Volumes de pression aux sommets et aux demi-cellules aboutées, flux aux centres."""

    def __init__(self, case, grid):
        self.case = case
        self.nodes = [node["id"] for node in case["network"]["nodes"]]
        self.indices = {node: i for i, node in enumerate(self.nodes)}
        p_node_sq, q_pipe = steady_squared(case)
        if min(p_node_sq) <= 0:
            raise ValueError("Équilibre initial hors domaine des pressions positives")
        p_node = np.sqrt(p_node_sq)
        self.fixed = np.array([self.indices[node] for node in case["pressure_pa_abs"]])
        self.fixed_p = p_node[self.fixed]
        self.c_sq = case["contract"]["isothermal_sound_m_s"] ** 2
        left, right, area, length, friction, pressure, flow = [], [], [], [], [], list(p_node), []
        self.endpoints = {}
        for pipe, q in zip(case["network"]["edges"], q_pipe, strict=True):
            count = math.ceil(pipe["length_m"] / grid["max_cell_length_m"])
            dx = pipe["length_m"] / count
            diameter = pipe["diameter_m"]
            section = math.pi * diameter**2 / 4.0
            start, end = self.indices[pipe["from"]], self.indices[pipe["to"]]
            internal = list(range(len(pressure), len(pressure) + count - 1))
            pipe_indices = [start, *internal, end]
            self.endpoints[pipe["id"]] = (len(flow), len(flow) + count - 1)
            pressure.extend(np.sqrt(np.linspace(p_node[start]**2, p_node[end]**2, count + 1)[1:-1]))
            left.extend(pipe_indices[:-1])
            right.extend(pipe_indices[1:])
            area.extend([section] * count)
            length.extend([dx] * count)
            friction.extend([case["darcy"][pipe["id"]] * self.c_sq / (2 * diameter * section)] * count)
            flow.extend([q] * count)

        self.left, self.right = np.array(left), np.array(right)
        self.area, self.length, self.friction = map(np.array, (area, length, friction))
        self.volume = np.zeros(len(pressure))
        np.add.at(self.volume, self.left, self.area * self.length / 2)
        np.add.at(self.volume, self.right, self.area * self.length / 2)
        self.free = np.setdiff1d(np.arange(len(pressure)), self.fixed)
        self.n_p = len(self.free)
        self.n_q = len(flow)
        self.free_lookup = np.full(len(pressure), -1)
        self.free_lookup[self.free] = np.arange(self.n_p)
        self.network_incidence = incidence(self.left, self.right, len(pressure))
        self.free_incidence = self.network_incidence[self.free]
        self.injection_from_pressure_ports = -np.asarray(self.network_incidence[self.fixed].sum(axis=0)).ravel()
        self.pressure_flow_jac = diags(
            (FLOW_SCALE / PRESSURE_SCALE) * self.c_sq / self.volume[self.free]
        ) @ self.free_incidence
        self.stock_flow_jac = csr_matrix(self.injection_from_pressure_ports[None, :] * FLOW_SCALE / STOCK_SCALE)
        self.injection_lookup = np.array([self.free_lookup[self.indices[node]] for node in case["flow_kg_s"]])
        if np.any(self.injection_lookup < 0):
            raise ValueError("Soutirage sur une pression imposée")
        self.injection_values = np.array(list(case["flow_kg_s"].values()))
        self.profile_step = case["profile_step_s"]
        self.initial = np.r_[np.array(pressure)[self.free] / PRESSURE_SCALE, np.array(flow) / FLOW_SCALE, 0.0]
        self.pressure_template = np.empty(len(pressure))
        self.pressure_template[self.fixed] = self.fixed_p
        self.initial_stock = np.dot(self.volume, pressure) / self.c_sq

    def state(self, y):
        p = self.pressure_template.copy()
        p[self.free] = y[:self.n_p] * PRESSURE_SCALE
        return p, y[self.n_p:-1] * FLOW_SCALE

    def external_flows(self, time):
        position = min(time / self.profile_step, self.injection_values.shape[1] - 1)
        lo = min(int(position), self.injection_values.shape[1] - 2)
        fraction = position - lo
        return (1 - fraction) * self.injection_values[:, lo] + fraction * self.injection_values[:, lo + 1]

    def rhs(self, time, y):
        p, q = self.state(y)
        supply = self.external_flows(time)
        net_volumes = self.free_incidence @ q
        net_volumes[self.injection_lookup] += supply
        p_a, p_b = p[self.left], p[self.right]
        midpoint = (p_a + p_b) / 2
        dp = self.c_sq * net_volumes / self.volume[self.free]
        dq = -self.area * (p_b - p_a) / self.length - self.friction * q * np.abs(q) / midpoint
        boundary_mass_per_s = np.dot(self.injection_from_pressure_ports, q) + supply.sum()
        return np.r_[dp / PRESSURE_SCALE, dq / FLOW_SCALE, boundary_mass_per_s / STOCK_SCALE]

    def jac(self, _time, y):
        p, q = self.state(y)
        midpoint = (p[self.left] + p[self.right]) / 2
        loss_p = self.friction * q * np.abs(q) / (2 * midpoint**2)
        pressure_columns = np.r_[self.free_lookup[self.left], self.free_lookup[self.right]]
        cells = np.tile(np.arange(self.n_q), 2)
        gradients = np.r_[self.area / self.length + loss_p, -self.area / self.length + loss_p]
        keep = pressure_columns >= 0
        flow_pressure = coo_matrix(
            (gradients[keep] * PRESSURE_SCALE / FLOW_SCALE, (cells[keep], pressure_columns[keep])),
            shape=(self.n_q, self.n_p),
        ).tocsc()
        flow_flow = diags(-2 * self.friction * np.abs(q) / midpoint)
        return bmat([
            [None, self.pressure_flow_jac, csr_matrix((self.n_p, 1))],
            [flow_pressure, flow_flow, csr_matrix((self.n_q, 1))],
            [None, self.stock_flow_jac, csr_matrix((1, 1))],
        ], format="csc")

    def endpoint_flows(self, time, y):
        p, q = self.state(y)
        dp = np.zeros(len(p))
        dp[self.free] = self.rhs(time, y)[:self.n_p] * PRESSURE_SCALE
        # Each terminal half-cell accounts for its own accumulation.
        half_weight = self.area * self.length / (2 * self.c_sq)
        inlet_flow = q + half_weight * dp[self.left]
        outlet_flow = q - half_weight * dp[self.right]
        return p, inlet_flow, outlet_flow

    def mach_domain(self, time, y):
        p, inlet_flow, outlet_flow = self.endpoint_flows(time, y)
        factor = math.sqrt(self.c_sq) / (self.area * self.case["contract"]["limits"]["max_mach_isothermal"])
        margins = np.minimum(p[self.left] - factor * np.abs(inlet_flow),
                             p[self.right] - factor * np.abs(outlet_flow))
        return float(np.min(margins) / PRESSURE_SCALE)

    mach_domain.terminal = True
    mach_domain.direction = -1

    def snapshot(self, time, y):
        p, inlet_flow, outlet_flow = self.endpoint_flows(time, y)
        stock = float(np.dot(self.volume, p) / self.c_sq)
        boundary_mass = float(y[-1] * STOCK_SCALE)
        c = math.sqrt(self.c_sq)
        mach = max(np.max(np.abs(inlet_flow) / (p[self.left] * self.area / c)),
                   np.max(np.abs(outlet_flow) / (p[self.right] * self.area / c)))
        if np.min(p) <= 0 or not np.isfinite(mach):
            raise ValueError(f"État gazeux invalide à {time:g} s")
        return {
            "time_s": float(time),
            "pressure_pa_abs": {node: float(p[i]) for i, node in enumerate(self.nodes)},
            "inlet_flow_kg_s": {name: float(inlet_flow[first]) for name, (first, _) in self.endpoints.items()},
            "outlet_flow_kg_s": {name: float(outlet_flow[last]) for name, (_, last) in self.endpoints.items()},
            "linepack_kg": stock,
            "cumulative_boundary_mass_kg": boundary_mass,
            "stock_defect_kg": stock - self.initial_stock - boundary_mass,
            "max_mach_isothermal": float(mach),
        }


def integrate(case, grid, horizon):
    if (np.__version__, scipy.__version__) != ("2.4.3", "1.17.1"):
        raise ValueError("NumPy 2.4.3 et SciPy 1.17.1 sont requis pour la recette figée")
    start = perf_counter()
    model = Volumes(case, grid)
    interval = case["contract"]["sample_interval_s"]
    if not (0 < horizon <= case["contract"]["duration_s"] and horizon % interval == 0):
        raise ValueError("Horizon hors plage ou incompatible avec les sorties communes")
    output_times = np.arange(0, horizon + 1, interval)
    if model.mach_domain(0, model.initial) <= 0:
        raise ValueError("État initial hors du domaine de comparaison en Mach")
    solution = solve_ivp(model.rhs, (0, horizon), model.initial, method="Radau", jac=model.jac,
                         t_eval=output_times, events=model.mach_domain,
                         rtol=2e-8, atol=2e-10, max_step=grid["dt_s"])
    if not solution.success:
        raise ValueError(f"Radau arrêté après t={solution.t[-1]:g} s : {solution.message}")
    left_domain = solution.t_events[0].size == 1
    if not left_domain and not np.array_equal(solution.t, output_times):
        raise ValueError("Radau n'a pas restitué l'horizon demandé")
    return {
        "engine": "scipy-radau",
        "versions": {"numpy": np.__version__, "scipy": scipy.__version__},
        "grid": grid,
        "size": case["size"],
        "variant": case["variant"],
        "status": "domain_exit" if left_domain else "converged",
        "mach_domain_exit_time_s": float(solution.t_events[0][0]) if left_domain else None,
        "cells": model.n_q,
        "rhs_evaluations": solution.nfev,
        "lu_factorizations": solution.nlu,
        "wall_seconds": perf_counter() - start,
        "readings": [model.snapshot(t, y) for t, y in zip(solution.t, solution.y.T, strict=True)],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", type=Path)
    parser.add_argument("grid")
    parser.add_argument("output", type=Path)
    parser.add_argument("--horizon", type=int)
    args = parser.parse_args()
    raw = args.case.read_bytes()
    case = json.loads(raw)
    grid = next(item for item in case["contract"]["grids"] if item["name"] == args.grid)
    results = integrate(case, grid, args.horizon or case["contract"]["duration_s"])
    results["case_sha256"] = sha256(raw).hexdigest()
    args.output.write_text(json.dumps(results, allow_nan=False) + "\n")
    print(f"Référence {case['size']} {args.grid} : {len(results['readings'])} sorties, "
          f"{results['cells']} mailles, {results['wall_seconds']:.2f} s")


if __name__ == "__main__":
    main()
