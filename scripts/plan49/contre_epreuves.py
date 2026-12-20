"""Rejoue puis altère séparément les témoins exportés par test-c10-browser."""
from copy import deepcopy
from pathlib import Path
import sys

from audit_c10 import NODE, check_plan, check_charges, comptage


def verify(data, reader, changes):
    reader(data)
    for path, replacement in changes:
        mutated = deepcopy(data)
        parent = mutated
        for key in path[:-1]:
            parent = parent[key]
        parent[path[-1]] = replacement
        try:
            reader(mutated)
        except ValueError:
            continue
        raise RuntimeError(f"modification non détectée {path}")
    return len(changes)


def main(folder):
    plan = ["dossier", "plan"]
    states = ["histories", 1]
    run = ["dossier", "executions", 1]
    flows = ["boundary_profiles", "mass_injection_kg_s", NODE, "points"]
    q = states + [21, "quality"]
    delivery = q + ["delivery_audit_cumulative"]
    outage_run = ["dossier", "executions", 2, "request"]
    cost = run + ["report", "transport_cost", "report"]
    client = cost + ["deliveries", NODE]
    n = verify(comptage.load((folder / "plan.json").read_bytes()), check_plan, [
        (plan + ["variants", 0, "nomination", "issued_at_utc"], "2025-10-26T05:00:01Z"),
        (plan + ["forecast", "nodes", NODE, "slots", 21, "start_utc"], "2025-10-26T00:00:00Z"),
        (plan + ["forecast", "nodes", NODE, "slots", 0, "last_input_receipt_utc"], "2025-10-25T04:00:01Z"),
        (plan + ["cut_s"], 89999),
        (run + ["request"] + flows + [-1, "value"], -1),
        (states + [24, "linepack_kg"], 0),
        (states + [25, "outlet_mass_flow_kg_s", "tube-c10"], 0),
        (run + ["outcome", "complete"], False),
        (run + ["report", "last_accepted_time_s"], 172800),
        (outage_run + ["events", 0, "time_s"], 89999),
        (outage_run + ["events", 1, "action"], "close"),
        (plan + ["variants", 1, "outages", 0, "until_s"], 93000),
    ])
    n += verify(comptage.load((folder / "charges.json").read_bytes()), check_charges, [
        (states + [21, "time_s"], 75600),
        (states + [24, "pressure_pa_abs", NODE], 1),
        (delivery + ["basis", "metering_temperature"], "c0"),
        (q + ["node_properties", NODE, "pcs_j_m3"], 1),
        (delivery + ["deliveries", NODE, "mass_kg"], 2),
        (delivery + ["deliveries", NODE, "reference_volume_m3"], 10),
        (run + ["report", "delivery_audit", "source_mass_balance", "withdrawn", "initial_stock_kg"], 0),
        (cost + ["total_input_eur"], 0),
        (cost + ["closing_stock", "mass_kg"], 1000),
        (client + ["gas_eur"], 0),
        (client + ["shared_eur"], 0),
        (client + ["total_eur"], 0),
        (client + ["total_eur_per_mwh_gross"], 0),
        (["dossier", "executions", 2, "report", "transport_cost"], 0),
    ])
    print(f"Deux témoins conformes et {n} modifications détectées")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
