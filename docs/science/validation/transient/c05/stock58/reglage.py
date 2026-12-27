"""Proposer la seule pression finale de source_11, sans modifier les programmes témoins."""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "relaxation57"))
import controler as ref

BASE = json.loads((ref.HERE / "corrige.json").read_text())["cases"]
# Premier essai des journées isolées (isolement55/README), arrondi au kg.
FIRST_KG = {"2476": 6931, "1590": 5245}


def original(code):
    path = ref.C05 / f"isolement55/{code}act.json"
    ref.check(ref.digest(path) == ref.MANIFEST[code]["actions"], "programme témoin")
    return json.loads(path.read_text())


def baseline(code, law):
    return BASE[code]["days"][f"j{code}-300-{law}.json"]


def initial_guess(code, stock_kg):
    """La pente historique sert seulement d'estimation pour le premier essai."""
    old = json.loads((ref.C05 / f"secteurs54/{code}act.json").read_text())
    current = original(code)
    ref.check(old[:-1] == current[:-1] and old[-1]["delta_kg_s"] == current[-1]["delta_kg_s"],
              "programmes historiques incompatibles")
    start = current[-1]["delta_pa"]
    gain = FIRST_KG[code] / (old[-1]["delta_pa"] - start)
    return start - stock_kg / gain


def actions(code, delta):
    result = original(code)
    ref.check(ref.finite(delta) and result[-2]["delta_pa"] <= delta <= 0,
              "ajustement hors de la plage de recherche")
    result[-1]["delta_pa"] = delta
    return result


def write_once(path, data):
    if path.exists():
        ref.check(json.loads(path.read_text()) == data, f"contenu différent, {path}")
    else:
        with path.open("x") as stream:
            json.dump(data, stream, indent=2, allow_nan=False)
            stream.write("\n")


def prepare(root, code, law):
    folder = root / f"{code}-{law}"
    folder.mkdir(parents=True, exist_ok=True)
    path = root / "temoins" / f"j{code}-300-{law}.json"
    doc = json.loads(path.read_bytes())
    ref.configuration(doc, code, law, 300)
    row = ref.prior.summarize_day(doc["day"], original(code))
    ref.check(row["study_pass"], "témoin incomplet")
    write_once(folder / "1-act.json", actions(code, initial_guess(code, row["stock_change_kg"])))
    return folder
