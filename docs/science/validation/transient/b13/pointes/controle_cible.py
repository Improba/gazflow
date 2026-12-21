"""Relecture des quatre secondes passes sans interpoler les valeurs rapportées."""
import json
from pathlib import Path
import sys
from cibler import target
from extrema_pointes import HOURS, difference, minima, read


def review(first, second):
    for ramp in ("r001", "r1", "r5", "r10"):
        folder = second / ramp / "target"
        predicted = target(json.loads((first / ramp / "a1800-run1/samples.json").read_text()))
        detail = json.loads((folder / "record.json").read_text())
        stats = detail["detail"]
        rows, digest = read(folder / "samples.json", None)
        reference, _ = read(first / ramp / "ref75/samples.json", 75)
        actual = {r["time_s"]: r for r in rows}
        if predicted not in actual:
            raise ValueError(f"{ramp} : cible manquante")
        deviations = {}
        for field in ("pressure_pa_abs", "mass_flow_kg_s", "linepack_kg"):
            def errors():
                for state in reference:
                    if state["time_s"] not in HOURS:
                        continue
                    a = state[field]
                    b = actual[state["time_s"]][field]
                    if isinstance(a, dict):
                        if a.keys() != b.keys():
                            raise ValueError("Jeux de valeurs distincts")
                        yield from (abs(a[k] - b[k]) for k in a)
                    else:
                        yield abs(a - b)
            deviations[field] = max(errors())
        yield dict(ramp=ramp, predicted_s=predicted, sha256=digest, simulation_ms=detail["duration_ms"],
                   accepted=stats["accepted_steps"], balance_kg=stats["linepack_balance_error_kg"],
                   minimum_s=minima(rows)[1][1], full_minus_ref75=difference(minima(rows), minima(reference)),
                   hourly_max_abs_vs_ref75=deviations)


if __name__ == "__main__":
    print(json.dumps(list(review(Path(sys.argv[1]), Path(sys.argv[2]))), indent=2, allow_nan=False))
