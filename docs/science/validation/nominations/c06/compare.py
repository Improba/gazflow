"""Compare deux ordonnancements des rejeux stationnaires du cas R09 C06."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import warnings


MAX_REPLAYS = 2
MIP_NODE_LIMIT = 128
MIP_SECONDS = 1.0


def verify(engine, fixture, name, selected, budget):
    result = subprocess.run(
        [str(engine), str(fixture), name, selected, str(budget)],
        capture_output=True, text=True, check=True, timeout=30,
    )
    return json.loads(result.stdout)


def mixed(engine, fixture, name, study, available):
    try:
        import numpy as np
        import scipy
        from scipy.optimize import Bounds, LinearConstraint, milp
        from scipy.optimize._highspy import _core
    except ImportError:
        return {"status": "unavailable", "proposals": []}

    highs_version = ".".join(str(getattr(_core, f"HIGHS_VERSION_{level}")) for level in ("MAJOR", "MINOR", "PATCH"))
    report = {
        "backend": {"scipy": scipy.__version__, "numpy": np.__version__, "highs": highs_version,
                    "python": sys.version.split()[0], "threads": 1, "seed": 0},
        "proposals": [],
    }
    ids = sorted(study["choices"])
    width = len(ids)
    costs = [study["choices"][key]["fixed_cost"] for key in ids]
    capacity = [study["choices"][key]["linear_capacity_kg_s"] for key in ids]
    objective = [(width + 1) * cost + index for index, cost in enumerate(costs)] + [0] * width
    enabled = np.array([key in available for key in ids], dtype=float)
    demand = study["demand_kg_s"]
    constraints = LinearConstraint(
        [[1] * width + [0] * width, [0] * width + [1] * width,
         *np.hstack((-np.diag(capacity), np.eye(width)))],
        [1, demand] + [-np.inf] * width, [1, demand] + [0] * width,
    )
    for _ in range(MAX_REPLAYS):
        with warnings.catch_warnings():
            # SciPy 1.17.1 relays these two native options verbatim to HiGHS.
            warnings.filterwarnings("ignore", message="Unrecognized options detected:.*HiGHS", category=RuntimeWarning)
            result = milp(objective, integrality=[1] * width + [0] * width,
                          bounds=Bounds(0, np.r_[enabled, capacity]), constraints=constraints,
                          options={"node_limit": MIP_NODE_LIMIT, "time_limit": MIP_SECONDS, "mip_rel_gap": 0.0,
                                   "threads": 1, "random_seed": 0})
        report["last_solver_status"] = int(result.status)
        if result.status == 2:
            return dict(report, status="model_exhausted")
        if result.status != 0 or result.x is None:
            return dict(report, status="solver_limit_or_error")
        selection, flows = np.split(result.x, 2)
        mask = np.rint(selection)
        eps = 1e-7
        if (not np.all(np.isfinite(result.x)) or np.max(np.abs(mask - selection)) > eps
                or np.any(mask < 0) or np.any(mask > enabled) or mask.sum() != 1
                or np.any(flows < -eps) or np.any(flows - mask * capacity > eps)
                or abs(flows.sum() - demand) > eps):
            return dict(report, status="invalid_solver_proposal")
        index = int(np.flatnonzero(mask)[0])
        candidate = {
            "schema_version": "gazflow-c06-candidate/v1",
            "case_sha256": hashlib.sha256(fixture.read_bytes()).hexdigest(),
            "scenario": name,
            "choices": {"machine": ids[index]},
        }
        replay = verify(engine, fixture, name, json.dumps(candidate), 1)["trials"][0]
        if replay["choice"] != ids[index]:
            raise ValueError("le rejeu a changé la configuration proposée")
        report["proposals"].append({"candidate": candidate, "replay": replay["replay"]})
        if replay["replay"]["verdict"] == "verified":
            return dict(report, status="verified_witness")
        enabled[index] = 0
    return dict(report, status="replay_budget_reached" if enabled.any() else "model_exhausted")


def best_verified(report):
    valid = [trial for trial in report["trials"] if trial["replay"]["verdict"] == "verified"]
    return min(valid, key=lambda trial: (trial["replay"]["cost"], trial["choice"]), default=None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path, help="exécutable du rejeu Rust ou commande enveloppe")
    parser.add_argument("output", type=Path)
    parser.add_argument("--without-milp", action="store_true")
    args = parser.parse_args()
    fixture = Path(__file__).with_name("cas-r09.json").resolve()
    study = json.loads(fixture.read_bytes())
    report = {
        "schema_version": "gazflow-c06-comparison/v1",
        "fixture_sha256": hashlib.sha256(fixture.read_bytes()).hexdigest(),
        "budget": {"exhaustive_replays": MAX_REPLAYS, "mixed_replays": MAX_REPLAYS,
                   "mip_node_limit_per_call": MIP_NODE_LIMIT, "mip_seconds_per_call": MIP_SECONDS},
        "cases": {},
    }
    for name, scenario in study["cases"].items():
        reference = verify(args.engine.resolve(), fixture, name, "all", MAX_REPLAYS)
        available = set(study["choices"]) - set(scenario["unavailable"])
        if reference["remaining"] or reference["examined"] != len(available):
            raise RuntimeError("référence exhaustive incomplète sur ce témoin")
        baseline = best_verified(reference)
        search = ({"status": "disabled", "proposals": []} if args.without_milp
                  else mixed(args.engine.resolve(), fixture, name, study, available))
        if search["status"] == "verified_witness":
            last = search["proposals"][-1]
            if baseline is None or last["candidate"]["choices"]["machine"] != baseline["choice"]:
                raise RuntimeError("premier point vérifié différent de la référence sur ce témoin")
            if last["replay"]["cost"] != baseline["replay"]["cost"]:
                raise RuntimeError("coûts différents au même service")
        report["cases"][name] = {"exhaustive": reference, "best_verified": baseline, "mixed": search}
    args.output.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
    for name, row in report["cases"].items():
        best = row["best_verified"]
        print(name, row["exhaustive"]["examined"], len(row["mixed"]["proposals"]),
              row["mixed"]["status"], best["replay"]["cost"] if best else None)
    if not args.without_milp and any(c["mixed"]["status"] == "unavailable" for c in report["cases"].values()):
        print("Solveur mixte indisponible, référence exhaustive calculée.", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
