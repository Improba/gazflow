"""Isoler les trois ouvrages sans débit des départs de secteurs54, à bornes inchangées."""
from copy import deepcopy
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "secteurs54"))
from preparer import check, read, save, seed

REGULATORS = ("controlValve_2", "controlValve_13")
STATION = "compressorStation_8"
POCKET = "innode_1"  # cinq nœuds sans client ni source, derrière le régulateur 2


def isolate(commands, result):
    """Fermer uniquement ce qui ne transporte rien, et conserver la pression de la poche."""
    for key in (*REGULATORS, STATION):
        check(result["flow"][key] == 0., f"{key} transporte du gaz")
    c = deepcopy(commands)
    check(not set(REGULATORS) & (set(c["closed_regulators"]) | set(c["targets_pa"])), "régulateur commandé")
    check(STATION not in c["stopped_stations"], "station déjà arrêtée")
    check(POCKET not in c["external_references_pa"], "poche déjà ancrée")
    c["closed_regulators"] = sorted([*c["closed_regulators"], *REGULATORS])
    c["stopped_stations"] = sorted([*c["stopped_stations"], STATION])
    c["external_references_pa"][POCKET] = result["p"][POCKET]
    return c


if __name__ == "__main__":
    source, out = map(Path, sys.argv[1:])
    for code in ("1590", "2476"):
        doc = read(source / f"z{code}-res.json")
        save(out / f"i{code}.json", isolate(read(source / f"z{code}.json"), doc["result"]))
        (out / f"i{code}-seed.json").write_text(json.dumps(seed(doc)))
