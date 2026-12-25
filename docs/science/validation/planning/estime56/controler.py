"""Rejouer le choix de 6 h depuis un état estimé et lire son regret dans matin55."""
from decimal import localcontext
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import sys

MATIN = Path(__file__).resolve().parents[1] / "matin55"
spec = importlib.util.spec_from_file_location("matin55", MATIN / "controler.py")
matin = importlib.util.module_from_spec(spec)
spec.loader.exec_module(matin)
require = matin.require

# État de minuit estimé, par loi de stockage de la chaîne amont (voir README, « Reproduire »).
# Isotherme : campagne E de replan50, calcul publié le 23 décembre 2026.
MIDNIGHT_SHA = {"thermal_relaxation": "753c3e225f8faf2914fcff5f50270c117c6ac58ae64feba5bfe4e24759dd6af6",
                "isothermal": "5b1c6762f6a2da399306eea6688e1cce7d3fbb8ff6a87149b28223d1e27fda55"}
MIDNIGHT_PA = 4790000.
READINGS = {"compte": [0.2, 0.2, -3.9], "aveugle": [0., 0., 0.]}
TRUTH = [0.25, 0.25, -3.75]


def check_tracking(header, readings, midnight, law):
    """Le suivi de minuit à 6 h n'utilise que l'estimation, les commandes et les relevés."""
    require(header["event"] == "initial" and header["trial"] == "suivi"
            and header["offset_s"] == matin.CUT, "programme de suivi")
    require(header["archive_sha256"] == sha256(midnight).hexdigest() == MIDNIGHT_SHA[law], "état de minuit")
    require(matin.storage_law(header["stamp"]) == law, "loi de stockage du suivi")
    nodes = {k["time_s"]: k["conditions"] for k in header["schedule"]["knots"]}
    nominal = None
    for hour, level, extra in zip((0, 3, 6), (MIDNIGHT_PA, matin.BASE, matin.PEAK), readings,
                                  strict=True):
        knot = nodes[3600*hour]
        valve = knot["regulation"][matin.ref.VALVE][matin.ref.SETTING]
        other = knot["regulation"]["controlValve_18"][matin.ref.SETTING]
        require((valve, other) == (level, matin.OTHER), f"commandes à {hour} h")
        flow = knot["mass_injection_kg_s"][matin.controle50.SINK] + extra
        nominal = flow if nominal is None else nominal
        require(abs(flow - nominal) < 1e-12, f"relevé à {hour} h")
    return nominal


def state_error(estimate, truth, reference=None):
    """Erreur de l'état estimé : stock S, stock ramené à T_ref (S0) si fourni, pression."""
    node = max(truth["p"], key=lambda n: abs(estimate["p"][n] - truth["p"][n]))
    error = dict(linepack_kg=estimate["linepack_kg"] - truth["linepack_kg"],
                 largest_pressure_pa=estimate["p"][node] - truth["p"][node], node=node)
    if reference is not None:
        error["reference_linepack_kg"] = reference[0] - reference[1]
    return error


class Estimated(matin.Bench):
    """Les prévisions partent de l'état estimé. Le stock nominal reste celui du stationnaire."""

    def __init__(self, folder, day1, steady, data):
        super().__init__(day1, folder / "suivi.jsonl", folder / "h30.json", steady, data)


def samples(path):
    with path.open() as stream:
        header = json.loads(next(stream))
        rows = [json.loads(line) for line in stream]
    require(rows[-1]["event"] == "complete" and rows[-2]["time_s"] == matin.START, "suivi interrompu")
    return header, rows[-2]


def run(root, truth_path, midnight, day1, steady, data, published=MATIN / "resultats.json"):
    with truth_path.open() as stream:
        truth = next(r for r in map(json.loads, stream)
                     if r["event"] == "sample" and r["time_s"] == matin.START)
    published = json.loads(Path(published).read_text())
    require(sha256(json.dumps(truth["pipes"], sort_keys=True).encode()).digest()
            == sha256(json.dumps(json.loads((truth_path.parent / "h30.json").read_text())
                                 ["state"]["pipes"], sort_keys=True).encode()).digest(), "état vrai")
    answers = {}
    for case, readings in READINGS.items():
        folder = root / case
        require(json.loads((folder / "releves.json").read_text()) == readings, "relevés")
        header, last = samples(folder / "suivi.jsonl")
        bench = Estimated(folder, day1, steady, data)
        check_tracking(header, readings, midnight.read_bytes(), bench.law)
        day, module = bench.reader()
        reference = [bench.reference_stock(day, module, row)[1] for row in (last, truth)]
        choice = matin.compare(folder / "prev", "annoncee", bench)
        verdict = (matin.judge(choice, published["actual"])
                   if choice["rankings"] and published["actual"]["rankings"] else None)
        answers[case] = dict(readings_kg_s=readings, true_kg_s=TRUTH,
                             state_error=state_error(last, truth, reference), forecast=choice,
                             verdict=verdict)
    return answers


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        print(json.dumps(run(*map(Path, sys.argv[1:])), indent=1, ensure_ascii=False, allow_nan=False))
