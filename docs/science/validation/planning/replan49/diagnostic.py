"""Localiser le défaut du maintien prévu dans la variante C, sans modifier la trajectoire."""
from decimal import Decimal as D, localcontext
from hashlib import sha256
import json
from pathlib import Path
import sys

from controle import CUT, DT, STRICT_SHA, c12, prior, require


def density(pair):
    return sum(D(pt["density_kg_m3"]) for pt in pair)/2


def defect(start, rows, volumes):
    """Télescoper les densités en décimal avant de les multiplier par les volumes XML."""
    last = rows[-1]
    per_pipe = {}
    ports = D(0)
    for k, v in volumes.items():
        flux = DT*sum(D(r["pipes"][k][0]["mass_flow_kg_s"]) -
                      D(r["pipes"][k][1]["mass_flow_kg_s"]) for r in rows)
        ports += flux
        change = v*(density(last["pipes"][k]) - density(start[k]))
        per_pipe[k] = change - flux
    external = DT*sum(sum(D(q) for q in r["injections"].values() if q)
                      - D(r["station"]["fuel_kg_s"]) for r in rows)
    solver = sum(D(r["step_error_kg"]) for r in rows)
    cells = sum(per_pipe.values())
    different = cells + ports - external
    top = sorted(per_pipe, key=lambda k: -abs(per_pipe[k]))[:5]
    return dict(steps=len(rows), positive_steps=sum(r["step_error_kg"] > 0 for r in rows),
                cells_kg=float(cells), nodes_kg=float(ports-external),
                independent_kg=float(different), solver_sum_kg=float(solver),
                solver_minus_independent_kg=float(solver-different),
                top_pipes_kg={k: float(per_pipe[k]) for k in top})


def inspect(folder, steady, data):
    report = json.loads((folder / "verification/rapport.json").read_bytes())
    require(report["protocol_sha256"] == STRICT_SHA and
            report["steady_sha256"] == sha256(steady.read_bytes()).hexdigest(), "contrôle C")
    volumes = prior.volumes(data)
    digest = sha256()
    rows = []
    with (folder / "plans/hold.jsonl").open("rb") as stream:
        first = json.loads(next(stream))["pipes"]
        for _ in range(CUT//DT):
            raw = next(stream)
            digest.update(raw)
            rows.append(json.loads(raw))
        require(json.loads(next(stream))["event"] == "complete" and not stream.read(1), "fin")
    require(digest.hexdigest() == report["executions"]["hold"]["samples_sha256"], "journal modifié")
    full = defect(first, rows, volumes)
    account = report["forecast"]["day2"]["hold"]
    c12.near(full["independent_kg"], account["independent_defect_kg"], 1e-20, "défaut")
    n = len(rows)//2
    tail = defect(rows[n-1]["pipes"], rows[n:], volumes)
    last = rows[-1]["pipes"]
    before = rows[-2]["pipes"]
    key = next(iter(tail["top_pipes_kg"]))
    a, b = [D(pt["mass_flow_kg_s"]) for pt in last[key]]
    scale = volumes[key]*(density(last[key])+density(before[key]))/DT + abs(a) + abs(b)
    local = volumes[key]*(density(last[key])-density(before[key]))/DT + b-a
    unchanged = 0
    for previous, current in zip(rows[-2::-1], rows[::-1]):
        if any(previous["pipes"][k][i]["density_kg_m3"] != current["pipes"][k][i]["density_kg_m3"]
               for k in volumes for i in (0, 1)):
            break
        unchanged += 1
    return dict(samples_sha256=digest.hexdigest(), day2=full, second_half=tail,
                cumulative_addition_gap_kg=float(D(account["solver_balance_kg"]) -
                                                 sum(D(r["step_error_kg"]) for r in rows)),
                final_unchanged_density_steps=unchanged, last_step_dominant_pipe=key,
                inlet_kg_s=float(a), outlet_kg_s=float(b), continuity_kg_s=float(local),
                continuity_scale_kg_s=float(scale), normalized_residual=float(abs(local)/scale),
                roundoff_allowance_kg_s=float(8*D(sys.float_info.epsilon)*scale))


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        result = inspect(*map(Path, sys.argv[1:]))
    print(json.dumps(result, indent=2, allow_nan=False))
