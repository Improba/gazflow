"""Effet de la longueur des mailles à pas et sélection constants."""
import json
from pathlib import Path
import sys

from sondes import HERE, gap, require
from maillage import read_start
from campagne import bank, selection

sys.path.insert(0, str(HERE.parent/"convergence58"))
import diagnostic

MESHES = (2000, 1000, 500, 250, 125)


def relative(series, initial):
    return {t: {n: p-initial[n] for n, p in sample.items()} for t, sample in series.items()}


def contrast(a, b):
    old, x = a
    new, y = b
    require(old["modes"].keys() == new["modes"].keys(), "organes")
    switches = [k for k in old["modes"] if old["modes"][k]["mode"] != new["modes"][k]["mode"]]
    return dict(steady=gap({0: old["p"]}, {0: new["p"]}), modes_changed=sorted(switches),
                absolute=gap(x, y), excursion=gap(relative(x, old["p"]), relative(y, new["p"])))


def pocket(net, doc, initial):
    diagnostic.check_ports(net[1])
    r = doc["result"]
    for k in ("controlValve_40", "controlValve_78", "resistor_27"):
        require(abs(r["flow"][k]) < 1e-10, "poche active")
    for n in ("innode_4", "innode_3133"):
        node = net[0][n]
        require(bank.bar(node, "pressureMin") <= initial <= bank.bar(node, "pressureMax"),
                "pression hors bornes")
    require(initial <= min(r["p"]["innode_987"], r["p"]["innode_1785"]) + diagnostic.LOSS_PA,
            "pression au-dessus du seuil d'ouverture")
    check = diagnostic.inspect(initial, doc["day"]["steps"])
    require(check["max_abs_flow_kg_s"] <= diagnostic.FLOW_TOLERANCE and
            max(check[k] for k in ("max_rise_pa", "max_above_envelope_pa", "max_gap_4_3133_pa",
                                    "max_boundary_error_pa", "max_euler_error_pa"))
            <= diagnostic.FROZEN_PA, "pression ou débit de la poche")
    return dict(r, p=dict(r["p"], innode_4=initial, innode_3133=initial))


def study(archive, directory, code, series="espace"):
    reference = json.loads((directory/f"maillage500-{code}-75.json").read_bytes())
    frozen = reference["day"]["refinement"]
    net = bank.prior.load(archive)
    require(frozen == selection(net[1], reference["result"]), "liste figée")
    result = dict(selection=bank.fingerprint(frozen), runs={}, comparisons={})
    previous = None
    for m in MESHES:
        row, x, _, _ = read_start(archive, directory, code, 75, m, frozen, series)
        require(list(x) == [9.375*i for i in range(1, 33)], "grille non uniforme")
        doc = json.loads((directory/f"{series}{m}-{code}.json").read_bytes())
        r = doc["result"]
        row["steady_pocket_pa"] = r["p"]["innode_4"]
        if series == "poche":
            base = json.loads((directory/f"espace{m}-{code}.json").read_bytes())
            require(base["result"] == r and base["day"]["initial_mass_kg"] == row["initial_mass_kg"],
                    "permanent ou masse différents")
            anchor = result.setdefault("anchor_pa", row["steady_pocket_pa"])
            require(doc["day"]["pocket_start_pa"] == anchor, "pression initiale de poche")
            r = pocket(net, doc, anchor)
        state = (r, x)
        result["runs"][str(m)] = row
        if previous is not None:
            result["comparisons"][f"{2*m}-{m}"] = contrast(previous, state)
        previous = state
    return result


if __name__ == "__main__":
    series = "poche" if sys.argv[3:] == ["--poche"] else "espace"
    print(json.dumps({code: study(Path(sys.argv[1]), Path(sys.argv[2]), code, series)
                      for code in ("1590", "2476")}, indent=2, allow_nan=False))
