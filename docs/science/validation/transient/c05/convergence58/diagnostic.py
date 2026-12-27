"""Contrôler le maintien de la poche de GasLib-4197 aux fins de pas acceptées."""
import argparse
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("relaxation57", HERE.parent / "relaxation57/controler.py")
bank = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bank)


CLOSED = "automatic_closed"
BOUNDARY = {"closing_boundary": "wide_open"}
DOWNSTREAM = {40: 987, 78: 1785}
PRESSURES = (4, 3133, 987, 1785, 1758)
LOSS_PA = 200000.0  # Deux pertes fixes de 1 bar par régulateur, vérifiées sur les XML.
FROZEN_PA = bank.composition.FROZEN_PA
FLOW_TOLERANCE = 1e-8


def check_ports(links):
    for valve, node in DOWNSTREAM.items():
        link = links[f"controlValve_{valve}"]
        bank.check(link.attrib["from"] == "innode_3133"
                   and link.attrib["to"] == f"innode_{node}", "orientation modifiée")
        loss = sum(bank.bar(link, side) for side in ("pressureLossIn", "pressureLossOut"))
        bank.check(loss == LOSS_PA, "pertes modifiées")


def mode(value):
    bank.check(value["element"] == "regulator" and value["mode"] in (CLOSED, BOUNDARY),
               "mode incompatible avec un débit nul")
    return "closed" if value["mode"] == CLOSED else "boundary"


def inspect(initial, steps, initial_modes=None):
    """Le minimum aux fins de pas est un majorant, le trapèze peut passer plus bas."""
    bank.check(steps and bank.finite(initial) and initial > 0, "pas ou départ absent")
    t, previous, cap = 0., initial, initial
    rises, excesses, transitions = [], [], []
    modes = initial_modes
    worst_flow = max_gap = max_floor = boundary_error = euler_error = 0.
    for step in steps:
        end = step["t_s"]
        bank.check("pocket" in step, "trace sans instrumentation de la poche")
        p = step["pocket"]
        bank.check(bank.finite(end) and t < end <= 86400, "dates non croissantes")
        bank.check(p["integrator"] in ("implicit_euler", "tr_bdf2") and
                   bank.finite(p["stage_floor_s"]) and p["stage_floor_s"] > 0, "méthode ou plancher")
        max_floor = max(max_floor, p["stage_floor_s"])
        for n in PRESSURES:
            measure = p[f"p_{n}_pa"]
            bank.check(bank.finite(measure) and measure > 0, "pression manquante ou invalide")
            if "p" in step:
                bank.check(measure == step["p"][f"innode_{n}"], "pression horaire incohérente")
        current = p["p_3133_pa"]
        max_gap = max(max_gap, abs(current - p["p_4_pa"]))
        observed = []
        for valve, outlet in DOWNSTREAM.items():
            flow = p[f"q_{valve}_kg_s"]
            bank.check(bank.finite(flow), "débit invalide")
            worst_flow = max(worst_flow, abs(flow))
            observed.append(mode(p[f"mode_{valve}"]))
            if observed[-1] == "boundary":
                residual = current - p[f"p_{outlet}_pa"] - LOSS_PA
                boundary_error = max(boundary_error, abs(residual))
        if modes is not None and modes != observed:
            transitions.append(dict(interval_s=[t, end], before=modes, after=observed))
        modes = observed
        limit = min(p[f"p_{n}_pa"] for n in DOWNSTREAM.values()) + LOSS_PA
        if p["integrator"] == "implicit_euler":
            euler_error = max(euler_error, abs(current - min(previous, limit)))
        cap = min(cap, limit)
        rises.append((current - previous, t, end))
        excesses.append((current - cap, end))
        t, previous = end, current
    rise, left, right = max(rises, key=lambda row: row[0])
    excess, at = max(excesses, key=lambda row: row[0])
    return dict(observed_steps=len(steps), last_s=t, max_abs_flow_kg_s=worst_flow,
                max_observed_stage_floor_s=max_floor,
                max_boundary_error_pa=boundary_error, max_euler_error_pa=euler_error,
                max_gap_4_3133_pa=max_gap, positive_increments=sum(r > FROZEN_PA for r, *_ in rises),
                max_rise_pa=max(0., rise), rise_interval_s=[left, right] if rise > 0 else None,
                max_above_envelope_pa=max(0., excess), above_at_s=at if excess > 0 else None,
                transitions_40_78=transitions,
                endpoint_checks_pass=(t == 86400 and worst_flow <= FLOW_TOLERANCE and
                                      max(rise, excess, max_gap, boundary_error, euler_error) <= FROZEN_PA))


def case(trace):
    for code in bank.CODES:
        for grid in bank.GRIDS:
            for law in bank.LAWS:
                if trace.name == f"j{code}-{grid}-{law}.json":
                    return code, grid, law
    raise ValueError(f"cas inconnu {trace.name}")


def analyze(archive, seeds, trace):
    """Reprendre les contrôles historiques de limites, d'amorce et de sollicitation."""
    code, grid, law = case(trace)
    doc = json.loads(trace.read_bytes())
    actions = bank.inputs(archive, seeds, code)
    net = bank.prior.load(archive)
    check_ports(net[1])
    stationary = bank.prior.stationary(archive, net, code, doc)
    bank.check(stationary["technical_pass"] and stationary["limits_checked"] == 23284,
               "départ stationnaire")
    bounds = {n: (bank.bar(e, "pressureMin"), bank.bar(e, "pressureMax")) for n, e in net[0].items()}
    flows = bank.monitor_flows(net[1], doc["bounds_density_kg_m3"])
    row, hours = bank.analyze(doc, code, law, grid, bounds, flows, actions, True)
    day = doc["day"]
    start = bank.fingerprint([doc[k] for k in ("conditions", "result", "bounds_density_kg_m3",
                                               "temperature_k", "nominated_reference_kg_s")]
                             + [day["initial_mass_kg"]])
    baseline = json.loads((bank.HERE / "corrige.json").read_text())["cases"][code]
    bank.check(start == baseline["initial_sha256"], "état initial différent")
    modes = [mode(doc["result"]["modes"][f"controlValve_{n}"]) for n in DOWNSTREAM]
    result = inspect(doc["result"]["p"]["innode_3133"], day["steps"], modes)
    result.update(trace=trace.name, sha256=bank.digest(trace), gates=row["gates"],
                  rejected=day["report"]["rejected"], min_step_s=row["smallest_step_s"],
                  max_step_s=row["largest_unobserved_interval_s"],
                  max_mass_defect_kg=row["recomputed_max_balance_kg"],
                  stock_change_kg=row["stock_change_kg"], plateau_s=row["plateau_3133_observed_s"],
                  p3133_4h_20h_pa=[hours[3600*h]["innode_3133"] for h in (4, 20)],
                  p1758_19h_pa=hours[68400]["innode_1758"])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("seeds", type=Path)
    parser.add_argument("traces", type=Path, nargs="+")
    args = parser.parse_args()
    reports = [analyze(args.archive, args.seeds, trace) for trace in args.traces]
    print(json.dumps(reports, indent=2, allow_nan=False, ensure_ascii=False))
    return 0 if all(r["endpoint_checks_pass"] and r["gates"]["limits_and_mass"] for r in reports) else 1


if __name__ == "__main__":
    sys.exit(main())
