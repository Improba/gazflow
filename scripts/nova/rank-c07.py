#!/usr/bin/env python3
"""Optional HiGHS backend for one GazFlow discrete ranking request on stdin."""
import json
import sys
import warnings

SCHEMA = "gazflow-discrete-ranking/v1"


def rank(request):
    import numpy as np
    from scipy.optimize import Bounds, LinearConstraint, milp
    from scipy.sparse import coo_array

    problem = request["problem"]
    if problem["schema_version"] != SCHEMA:
        raise ValueError("unsupported ranking schema")
    groups = {name: sorted(values, key=lambda row: row["id"])
              for name, values in sorted(problem["groups"].items())}
    excluded = request["excluded"]
    if not groups:
        return None if {} in excluded else candidate(problem, {})
    if any(not values for values in groups.values()):
        return None

    ids = [(group, alt["id"]) for group, values in groups.items() for alt in values]
    x = {pair: index for index, pair in enumerate(ids)}
    costs = [alt["weight"] for values in groups.values() for alt in values]
    integrality = [1] * len(x)
    limits = [1.0] * len(x)
    rows, cols, coeff, lower, upper = [], [], [], [], []

    def constraint(entries, lo, hi):
        for index, value in entries:
            rows.append(len(lower))
            cols.append(index)
            coeff.append(value)
        lower.append(lo)
        upper.append(hi)

    for name, values in groups.items():
        constraint([(x[name, alt["id"]], 1.0) for alt in values], 1.0, 1.0)
    for conflict in problem["incompatible"]:
        constraint([(x[item["group"], item["alternative"]], 1.0) for item in conflict], 0.0, 1.0)
    for choice in excluded:
        constraint([(x[group, alt], 1.0) for group, alt in choice.items()],
                   0.0, len(groups) - 1.0)

    for group, demand in problem["required_flow_kg_s"].items():
        terms = []
        for alt in groups[group]:
            capacity = alt["maximum_flow_kg_s"]
            ordinal = len(costs)
            costs.append(0.0)
            integrality.append(0)
            limits.append(capacity)
            constraint([(ordinal, 1.0), (x[group, alt["id"]], -capacity)], -np.inf, 0.0)
            terms.append((ordinal, 1.0))
        constraint(terms, demand, demand)

    matrix = coo_array((coeff, (rows, cols)), shape=(len(lower), len(costs))).tocsc()
    with warnings.catch_warnings():
        warnings.filterwarnings("ignore", message="Unrecognized options detected:.*HiGHS",
                                category=RuntimeWarning)
        result = milp(c=np.asarray(costs), integrality=np.asarray(integrality),
                      bounds=Bounds(np.zeros(len(costs)), np.asarray(limits)),
                      constraints=LinearConstraint(matrix, lower, upper),
                      options={"threads": 1, "random_seed": 0, "time_limit": 1.0,
                               "node_limit": 128, "mip_rel_gap": 0.0})
    if result.x is None:
        return None
    choice = {}
    for pair, index in x.items():
        flag = result.x[index]
        if abs(flag - round(flag)) > 1e-6:
            return None
        if flag >= 0.5:
            group, alternative = pair
            if group in choice:
                return None
            choice[group] = alternative
    return candidate(problem, choice) if choice.keys() == groups.keys() else None


def candidate(problem, choice):
    return {"schema_version": SCHEMA, "problem_sha256": problem["problem_sha256"],
            "choices": choice}


if __name__ == "__main__":
    try:
        json.dump(rank(json.load(sys.stdin)), sys.stdout, allow_nan=False)
    except (ImportError, KeyError, ValueError, RuntimeError) as error:
        print(f"ranker: {error}", file=sys.stderr)
        sys.exit(2)
