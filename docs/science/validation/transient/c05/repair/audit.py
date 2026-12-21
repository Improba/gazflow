"""Minimum decision deviations at two GasLib cuts and a frictional local reference."""
from collections import defaultdict, deque
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[6] / "scripts/r08-4197"))
from inventory import T_K, R, screen_inventory
from islands import kind
from nominations import FOLDER, withdrawals
from read import bar, check, value
from structural import boundary, graph, load, side, switches

BLOCKED = "controlValve_110"
LEAF = "controlValve_28"
FLOWS = ("sink_10", "sink_929", "sink_930", "sink_931")
ALTERNATIVES = (BLOCKED, "valve_413", "valve_421", "valve_422")
G = 9.80665
VISCOSITY = 1.1e-5


def adjacency(links, settings):
    result = defaultdict(list)
    for k, element in links.items():
        state, mode = settings.get(k, ("1", None))
        gas_type = kind(element)
        bypass = element.get("internalBypassRequired") == "1"
        if state == "0" or (mode == "bypass" and not bypass):
            continue
        u, v = element.attrib["from"], element.attrib["to"]
        if value(element, "flowMax", "1000m_cube_per_hour") > 0:
            result[u].append((v, k))
        can_reverse = gas_type not in {"controlValve", "compressorStation"} or (
            bypass and gas_type == "controlValve" and mode != "active"
        )
        if can_reverse and value(element, "flowMin", "1000m_cube_per_hour") < 0:
            result[v].append((u, k))
    return result


def reach(edges, sources):
    reached = set(sources)
    todo = deque(sorted(sources))
    while todo:
        for node, _ in edges[todo.popleft()]:
            if node not in reached:
                reached.add(node)
                todo.append(node)
    return reached


def decision_graphs(links, decisions):
    # A complete selection for the entries that have a counterpart in .net.
    settings = {e.attrib["id"]: (e.attrib["value"], e.get("mode"))
                for group in decisions for e in group[0]}
    owner, closed, bypass = switches(decisions)
    unavailable = {k for k in bypass if k in links
                   and links[k].get("internalBypassRequired") == "0"}
    relaxed = set(closed) | unavailable
    edges = graph(links, relaxed)
    area = side(edges, "sink_931", None)
    leaf = side(edges, "sink_178", None)
    check(leaf == {"sink_178"} and boundary(links, leaf) == {LEAF},
          "unexpected leaf cut")
    check(len(area) == 29 and boundary(links, area) == set(ALTERNATIVES),
          "unexpected 110 cut")
    check(len({owner[k] for k in (*ALTERNATIVES, LEAF)}) == 5,
          "the boundary witnesses must use distinct groups")
    # Independent negative control for 413: even the unoriented relaxation
    # reaches only the adjacent island. This holds for every CDF selection.
    branch_413 = side(graph(links, relaxed - {"valve_413"}), "sink_931", None)
    variants = {None: adjacency(links, settings)}
    for k in ALTERNATIVES:
        setting = ("1", "active" if k == BLOCKED else None)
        without_leaf = settings | {k: setting}
        variants[k] = adjacency(links, without_leaf)
        variants[k, LEAF] = adjacency(links, without_leaf | {LEAF: ("1", "active")})
    variants[LEAF] = adjacency(links, settings | {LEAF: ("1", "active")})
    return area, branch_413, variants, owner


def tree(links, area, root):
    """Orient the 26 pipes away from the single supply, leaving devices outside."""
    pipes = {k: e for k, e in links.items() if kind(e) == "pipe"
             and e.attrib["from"] in area and e.attrib["to"] in area}
    edges = graph(pipes, set())
    parents = {root: None}
    todo = [root]
    for u in todo:
        for v, k in edges[u]:
            if v not in parents:
                parents[v] = (u, k)
                todo.append(v)
            elif parents[u] != (v, k):
                raise ValueError("the pipes must form a tree")
    check(len(pipes) == 26 and len(todo) == len(pipes) + 1 and set(FLOWS) <= parents.keys(),
          "incomplete pipe tree")
    return parents


def darcy(q, diameter, roughness):
    re = 4 * abs(q) / (math.pi * diameter * VISCOSITY)
    if re <= 2000:
        return 64 / re if re else 0
    low, high = 1., 20.
    for _ in range(50):
        x = (low + high) / 2
        residual = x + 2 * math.log10(roughness / (3.7 * diameter) + 2.51 * x / re)
        if residual > 0:
            high = x
        else:
            low = x
    turbulent = ((high + low) / 2) ** -2
    t = min(1., (re - 2000) / 2000)
    w = t**3 * (10 - 15*t + 6*t*t)
    return (1-w)*64/re + w*turbulent


def allowed_pressure(node):
    return bar(node, "pressureMin"), bar(node, "pressureMax")


def bound_at_origin(a, b, low, high):
    return math.sqrt(max(0., (low*low - b)/a)), math.sqrt(max(0., (high*high - b)/a))


def rk4_squared_pressure(y, slope, force):
    """Direct integration of y' = -slope*y - force on unit-length coordinates."""
    step = 1/64
    for _ in range(64):
        k1 = -slope*y - force
        k2 = -slope*(y + step*k1/2) - force
        k3 = -slope*(y + step*k2/2) - force
        k4 = -slope*(y + step*k3) - force
        y += step*(k1 + 2*k2 + 2*k3 + k4)/6
    return y


def pipe_model(nodes, links, area, rates, root):
    parents = tree(links, area, root)
    source = nodes["source_11"]
    chi = 1000 * R * T_K / value(source, "molarMass", "kg_per_kmol")
    rho_normal = value(source, "normDensity", "kg_per_m_cube")
    demand = {k: float(rates.get(k, 0)) * rho_normal / 3600 for k in parents}
    flows = demand.copy()
    for v in reversed(list(parents)[1:]):
        u, _ = parents[v]
        flows[u] += flows[v]

    limits = {k: allowed_pressure(nodes[k]) for k in parents}
    coefficients = {root: (1., 0.)}
    equations = {}
    continuity = {v: -demand[v] for v in parents}
    continuity[root] += flows[root]
    for v, (u, key) in list(parents.items())[1:]:
        pipe = links[key]
        q = flows[v] if pipe.attrib["from"] == u else -flows[v]
        flow_min = value(pipe, "flowMin", "1000m_cube_per_hour") * rho_normal / 3.6
        flow_max = value(pipe, "flowMax", "1000m_cube_per_hour") * rho_normal / 3.6
        check(flow_min <= q <= flow_max, f"flow bounds on {key}")
        for k in (u, v):
            limits[k] = (limits[k][0], min(limits[k][1], bar(pipe, "pressureMax")))
        length = value(pipe, "length", "km")*1000
        diameter = value(pipe, "diameter", "mm")/1000
        roughness = value(pipe, "roughness", "mm")/1000
        section = math.pi*diameter**2/4
        elevation = value(nodes[v], "height", "m") - value(nodes[u], "height", "m")
        slope = 2*G*elevation / chi
        force = chi*length*darcy(flows[v], diameter, roughness)*flows[v]**2/(diameter*section**2)
        attenuation = math.exp(-slope)
        weighted_length = -math.expm1(-slope)/slope if slope else 1.
        a, b = coefficients[u]
        coefficients[v] = (a*attenuation, b*attenuation - force*weighted_length)
        equations[v] = (u, slope, force)
        continuity[u] -= flows[v]
        continuity[v] += flows[v]
    closure = max(abs(q) for q in continuity.values())
    check(closure < 1e-12 and sum(force > 0 for _, _, force in equations.values()) > 0,
          "continuity or friction witness")
    intervals = {k: bound_at_origin(*coefficients[k], *limits[k]) for k in parents}
    low_key = max(intervals, key=lambda k: intervals[k][0])
    high_key = min(intervals, key=lambda k: intervals[k][1])

    def residual(root_p):
        analytic = {k: math.sqrt(a*root_p**2 + b) for k, (a, b) in coefficients.items()}
        reference = {root: root_p**2}
        for v, (u, slope, force) in equations.items():
            reference[v] = rk4_squared_pressure(reference[u], slope, force)
        residual_pa = max(abs(p - math.sqrt(reference[k])) for k, p in analytic.items())
        check(residual_pa < 1e-6 and all(lo <= analytic[k] <= hi for k, (lo, hi) in limits.items()),
              "independent pressure check")
        return residual_pa

    return (intervals[low_key][0], intervals[high_key][1]), residual, flows[root], [low_key, high_key]


def midpoint(interval):
    return sum(interval)/2


def lift_regulator(nodes, regulator, downstream, demand):
    lo, hi = downstream
    tail, head = regulator.attrib["from"], regulator.attrib["to"]
    node_lo, node_hi = allowed_pressure(nodes[tail])
    out_lo, out_hi = allowed_pressure(nodes[head])
    pad = bar(regulator, "pressureLossIn") + bar(regulator, "pressureLossOut")
    d_min = pad + bar(regulator, "pressureDifferentialMin")
    d_max = pad + bar(regulator, "pressureDifferentialMax")
    minimum = max(node_lo, bar(regulator, "pressureInMin"))
    lo = max(lo, out_lo, minimum - d_max)
    hi = min(hi, out_hi, node_hi - d_min, bar(regulator, "pressureOutMax"))
    check(lo <= hi and 0 < demand <= 1000*value(regulator, "flowMax", "1000m_cube_per_hour"),
          "regulator pressure/flow range")
    return max(minimum, lo+d_min), min(node_hi, hi+d_max)


def local(nodes, links, area, rates, key):
    gate = links[key]
    if key == BLOCKED:
        root = links["controlValve_100"].attrib["to"]
    else:
        root = next(k for k in (gate.attrib["from"], gate.attrib["to"]) if k in area)
    pipe_range, residual, mass, active_nodes = pipe_model(nodes, links, area, rates, root)
    withdrawal = sum(rates[k] for k in FLOWS)
    if key == BLOCKED:
        root_p = midpoint(pipe_range)
        # The short connector 317 has equal port pressures and no loss.
        intermediate = lift_regulator(nodes, links["controlValve_100"], pipe_range, withdrawal)
        common = links["shortPipe_317"]
        check(common.attrib["from"] == gate.attrib["to"] and
              common.attrib["to"] == links["controlValve_100"].attrib["from"] and
              0 < withdrawal <= 1000*value(common, "flowMax", "1000m_cube_per_hour"),
              "short connector")
        external = lift_regulator(nodes, gate, intermediate, withdrawal)
        inner_at_root = lift_regulator(
            nodes, links["controlValve_100"], (root_p, root_p), withdrawal
        )
        inner_p = midpoint(inner_at_root)
        outer_p = midpoint(lift_regulator(nodes, gate, (inner_p, inner_p), withdrawal))
        witness = {root: root_p, common.attrib["from"]: inner_p, common.attrib["to"]: inner_p,
                   gate.attrib["from"]: outer_p}
    else:
        tail, head = gate.attrib["from"], gate.attrib["to"]
        outside = head if tail == root else tail
        lower, upper = allowed_pressure(nodes[outside])
        external = max(lower, pipe_range[0]), min(upper, pipe_range[1])
        q = withdrawal if head == root else -withdrawal
        check(1000*value(gate, "flowMin", "1000m_cube_per_hour") <= q <=
              1000*value(gate, "flowMax", "1000m_cube_per_hour"), "gate direction/capacity")
        pipe_range = external
        root_p = midpoint(pipe_range)
        witness = {root: root_p, outside: root_p}
    check(pipe_range[0] < pipe_range[1] and external[0] < external[1], "empty supply interval")
    return {
        "pipe_root": root, "root_pressure_pa_abs": pipe_range,
        "outer_port_pressure_pa_abs": external, "limiting_pipe_tree_nodes": active_nodes,
        "inflow_kg_s": mass, "pressure_witness_pa_abs": witness,
        "independent_pipe_pressure_difference_pa": residual(root_p),
    }


def audit(dat):
    nodes, links, hot, decisions = load(dat)
    area, branch_413, variants, owner = decision_graphs(links, decisions)
    inventory = screen_inventory(dat)
    expected = {k: "entry" if kind(nodes[k]) == "source" else "exit" for k in hot}
    cases = {"hot_2476": hot} | {
        Path(name).stem.removeprefix("nomination_"): withdrawals((dat / FOLDER / name).read_bytes(), expected)
        for name in inventory["undecided"]
    }
    output = {}
    for case, rates in cases.items():
        injections = {k for k, q in rates.items() if q < 0}
        demands = {k for k, q in rates.items() if q > 0}
        leaf_edit = (LEAF,) if "sink_178" in demands else ()
        check(area & rates.keys() == set(FLOWS) and not branch_413 & injections and
              any(rates[k] > 0 for k in FLOWS), "sector demand or injection")
        candidate = {k: sorted(demands - reach(variants[(k, *leaf_edit) if leaf_edit else k], injections))
                     for k in ALTERNATIVES}
        routes = [k for k in ALTERNATIVES if not candidate[k]]
        check(set(FLOWS) & set(candidate["valve_413"]), "413-only control")
        check(routes == [BLOCKED, "valve_421", "valve_422"], f"{case}: remaining graph cuts")
        baseline = sorted(demands - reach(variants[None], injections))
        check(set(FLOWS) & set(baseline) and
              set(FLOWS) & (demands - reach(variants[LEAF], injections)), "negative controls")
        output[case] = {
            "baseline_unreached": baseline,
            "only_413_with_needed_leaf_edit_unreached": candidate["valve_413"],
            "minimum_number_of_group_deviations_for_reachability": 1 + len(leaf_edit),
            "minimum_sets_of_groups": [[owner[d] for d in (*leaf_edit, k)] for k in routes],
            "sector_demand_normal_m3_h": str(sum(rates[k] for k in FLOWS)),
            "local_reference_by_inlet": {k: local(nodes, links, area, rates, k) for k in routes},
        }
        if leaf_edit:
            leaf = links[LEAF]
            output[case]["leaf_178_outer_port_pressure_pa_abs"] = lift_regulator(
                nodes, leaf, allowed_pressure(nodes["sink_178"]), rates["sink_178"]
            )
    return {
        "inputs_sha256": inventory["input_sha256"],
        "nomination_manifest_sha256": inventory["scn_manifest_sha256"],
        "graph_selection": {group.attrib["id"]: group[0].attrib["id"] for group in decisions if len(group) > 1},
        "unmatched_cdf_ids": sorted(owner.keys() - links.keys()),
        "area_413_node_count": len(branch_413),
        "ideal_gas_reference": {"source": "source_11", "temperature_k": T_K, "viscosity_pa_s": VISCOSITY},
        "cases": output, "global_physical_feasibility": "unassessed",
    }


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("audit.py DAT")
    print(json.dumps(audit(Path(sys.argv[1])), indent=2, allow_nan=False))
