"""Comparer séparément le départ sur maillage resserré, sans extrapolation à 24 h."""
import json
from pathlib import Path
import sys

from campagne import bank, selection, trajectory
from sondes import gap, front, samples, require, NODES


def read_start(archive, directory, code, grid, mesh=500, frozen=None, series="espace"):
    path = directory / (f"maillage{mesh}-{code}-{grid}.json" if frozen is None
                        else f"{series}{mesh}-{code}.json")
    doc = json.loads(path.read_bytes())
    program = bank.inputs(archive, directory/"reference/s2/inputs", code)
    net = bank.prior.load(archive)
    steady = bank.prior.stationary(archive, net, code, doc, mesh_m=mesh)
    require(steady["technical_pass"] and steady["limits_checked"] == 23284, "permanent")
    bank.configuration(doc, code, "thermal_relaxation", grid)
    day = doc["day"]
    cap = grid/16 if frozen is None else 9.375
    expected = selection(net[1], doc["result"]) if frozen is None else frozen
    require(day["mesh_m"] == mesh and day["restart_s"] == 0 and not day["windows"]
            and day["post_jump"] == dict(span_s=300., max_seconds=cap)
            and day["actions"] == program and day["sensitivity"] == "source"
            and day["parcel_reduction"] == dict(width=0.001, limit=8192)
            and day["refinement"] == expected, "scénario")
    steps = day["steps"]
    require("refusal" not in day and day["report"]["accepted"] == len(steps)
            and day["report"]["last_s"] == steps[-1]["t_s"] == 300., "durée")
    bounds = {n: (bank.bar(e, "pressureMin"), bank.bar(e, "pressureMax"))
              for n, e in net[0].items()}
    flows = bank.monitor_flows(net[1], doc["bounds_density_kg_m3"])
    balance, previous = 0., 0.
    for s in steps:
        require(0 < s["t_s"]-previous <= cap+1e-8, "résolution temporelle")
        previous = s["t_s"]
        require(not any(s[k] for k in ("high_nodes", "low_nodes", "high_pipes",
                                       "original_high_nodes", "flow_violations_kg_s")), "limites")
        require(bounds.keys() == s["p"].keys() and len(bounds) == 4197
                and all(lo-1 <= s["p"][k] <= hi+1 for k, (lo, hi) in bounds.items()), "pressions")
        require(all(lo-1e-8 <= s[k] <= hi+1e-8 for k, (lo, hi) in flows.items()), "débits")
        defect = s["linepack_kg"] - day["initial_mass_kg"] - s["net_boundary_kg"]
        for v in (defect, s["step_balance_kg"], s["cumulative_balance_kg"]):
            require(abs(v) <= 1e-7, "bilan")
            balance = max(balance, abs(v))
    row = dict(sha256=bank.digest(path), trajectory=trajectory(day), balance_kg=balance,
               steps=len(steps), rejected=day["report"]["rejected"], elapsed_s=day["elapsed_s"],
               initial=bank.fingerprint(doc["result"]), origin=day["origin_sha256"],
               selected=len(day["refinement"]["pipes"]), initial_mass_kg=day["initial_mass_kg"])
    return row, {s["t_s"]: s["p"] for s in steps}, samples(day), doc["result"]["p"]["innode_1758"]


def cross_check(directory, code, y):
    """Variation combinée du maillage, du permanent, des classes et du pas."""
    coarse, fine = [json.loads((directory / f"{stem}{code}-37.5.json").read_bytes())
                    for stem in ("auto", "maillage500-")]
    x = {t: v for t, v in samples(coarse["day"]).items() if t <= 300}
    require(len(x) == 32 and x.keys() <= y.keys(), "dates communes du départ")
    other = {t: y[t] for t in x}

    def relative(series, doc):
        p = doc["result"]["p"]
        return {t: {k: v-p[NODES[k]] for k, v in fields.items()} for t, fields in series.items()}

    return dict(absolute=gap(x, other), excursion=gap(relative(x, coarse), relative(other, fine)))


def check(archive, directory, code):
    one, a, x, p = read_start(archive, directory, code, 75)
    two, b, y, _ = read_start(archive, directory, code, 37.5)
    require(one["origin"] == two["origin"] and one["initial"] == two["initial"], "état initial")
    require(a.keys() <= b.keys() and len(a) >= 64, "dates non couvertes")
    nodes = gap(a, {t: b[t] for t in a})
    probes = gap(x, {t: y[t] for t in x})
    return dict(coarse=one, fine=two, common_dates=len(a), nodes=nodes,
                probes=probes, front=front(x, y, p), passed=nodes["under_5_pa"],
                cross_mesh=cross_check(directory, code, y))


if __name__ == "__main__":
    print(json.dumps({code: check(Path(sys.argv[1]), Path(sys.argv[2]), code)
                      for code in ("1590", "2476")}, indent=2, allow_nan=False))
