"""Rapport autonome de l'essai 11. Les quatre séries de l'interface en sont un sous-ensemble."""
import json
from pathlib import Path
from statistics import mean
import sys

from comparer import HERE, MEASURES, NAMES, compare, model, require


def export(binary):
    cli = compare(binary)
    require(cli == json.loads((HERE / "resultats.json").read_bytes()), "Résultats de la CLI modifiés")
    observed = json.loads((HERE / "mesures.json").read_bytes())["channels"]
    bench = json.loads((HERE.parent / "paroi/resultats.json").read_bytes())
    require(bench["observations_sha256"] == MEASURES, "Sources incompatibles")
    reference = next(case for case in bench["cases"]
                     if (case["model"], case["cells"], case["layers"]) == ("acier", 2048, 32))
    data = {}
    for names in (NAMES[:8], NAMES[8:]):
        simulation = model(binary, [observed[n]["distance_m"] for n in names])
        for j, name in enumerate(names):
            tap = observed[name]
            echo = simulation["sensors"][j]["reflection_s"]
            steel = bench["steel_drops_bar"][name]
            points = [[s["time_s"] * 1000, reading,
                       51.3 - s["pressures_pa_abs"][j] / 1e5, wall]
                      for s, reading, wall in zip(simulation["samples"][70:],
                                                  tap["drops_bar"]["0"], steel, strict=True)]
            after = [row for row in points if row[0] >= echo * 1000]
            ideal = cli["0"]["by_sensor"][name]["after"]
            require(len(after) == ideal["count"], "Nombre de retours différent")
            for column, score in [(2, ideal["reflected_mae_bar"]),
                                  (3, reference["by_sensor"][name]["after"]["mae_bar"])]:
                require(abs(mean(abs(r[column] - r[1]) for r in after) - score) < 0.00000051,
                        "Erreur par capteur différente")
            data[name] = dict(distance=tap["distance_m"], echo=echo * 1000, points=points)
    payload = json.dumps(data, ensure_ascii=False, allow_nan=False).replace("<", r"\u003c")
    return (HERE / "rapport.html").read_text(encoding="utf-8").replace("__SERIES__", payload)


if __name__ == "__main__":
    if len(sys.argv) != 2 or not Path(sys.argv[1]).is_file():
        raise SystemExit("Usage : python3 -B rapport.py /chemin/gazflow-back > azote.html")
    sys.stdout.buffer.write(export(sys.argv[1]).encode("utf-8"))
