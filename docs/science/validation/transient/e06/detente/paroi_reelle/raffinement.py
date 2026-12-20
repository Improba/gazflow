"""Diagnostic après campagne. Stabilité des écarts aux deux plus petits niveaux."""

import json

import etude as study
from etude import eu, prev
import lois


def small_drops(exe, report):
    data, positions, refs, _ = study.inputs()
    for law in study.LAWS:
        tab = lois.table(law, lois.FINE)
        for p0 in prev.PRESSURES:
            for n in prev.GRIDS:
                errors = []
                for f in prev.FACTORS:
                    case = next(c for c in report["cases"] if (c["law"], c["initial_pa"],
                                c["cells"], c["darcy"]) == (law, p0, n, f))
                    if n == prev.GRIDS[-1]:
                        rows = study.archived_rows(data, case["levels"])
                    else:
                        _, rows = study.simulate(exe, tab, data, positions, law, p0, n, f, refs)
                    replayed = prev.summary(rows)
                    for key in ("paired_mae_us", "clipped_mae_us"):
                        eu.require(abs(replayed[key] - case[key]) < .001, "rejeu différent")
                    eu.require(replayed["counts"]["paired"] == 42, "passages manquants")
                    errors.append([prev.summary(rows[i:i+11])["paired_mae_us"] for i in (0, 11)])
                yield law, p0, n, *(b-a for a, b in zip(*errors, strict=True))


if __name__ == "__main__":
    archive = json.loads((lois.HERE / "resultats.json").read_text())
    with lois.executable() as program:
        print("law,initial_pa,cells,delta_mae_2_us,delta_mae_5_us")
        for model, p, cells, two, five in small_drops(program, archive):
            print(f"{model},{p:.0f},{cells},{two:.3f},{five:.3f}")
