"""Diagnostic a posteriori des 24 délais d'air du banc autonome E06."""
import importlib.util
import json
from pathlib import Path

BASE = Path(__file__).resolve().parents[1] / "e06" / "branches50"
spec = importlib.util.spec_from_file_location("branches50", BASE / "comparer.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)


def classify(a, b):
    """Tous les résidus sont dans [a,b]. La bande de lecture reste inchangée."""
    if a > bench.BAND:
        return "tard"
    if b < -bench.BAND:
        return "tôt"
    if a >= -bench.BAND and b <= bench.BAND:
        return "accord"
    return "sensible"


def review(path, heat=0, contraction=False):
    runs = bench.read(path, heat)
    if contraction:
        bench.require(all(row["Cc"] == 0.62 for row in runs.values()), "contraction")
    readings = [bench.observations(shift) for shift in (-1, 0, 1)]
    verdicts = []
    for key in readings[1]:
        n, length, sensor = key
        times = [runs[n, length, k][f"t{sensor}_s"] for k in (440, 880)]
        bench.require(min(times) > 0, "passage manquant")
        errors = [t - r[key] for t in times for r in readings]
        verdicts.append((n, classify(min(errors), max(errors)), times[-1] - readings[1][key]))
    report = {}
    for group, select in (("tous", lambda n: True), ("N=0.07", lambda n: n == 0.07),
                          ("N>=0.24", lambda n: n >= 0.24)):
        sample = [(tag, e) for n, tag, e in verdicts if select(n)]
        counts = {tag: sum(v == tag for v, _ in sample)
                  for tag in ("accord", "tôt", "tard", "sensible")}
        # Diagnostic sur la grille fine et les lectures centrales. Le calcul
        # est retardé de d : pour chaque résidu e il faut |e + d| <= 0,20.
        lo = max(-bench.BAND - e for _, e in sample)
        hi = min(bench.BAND - e for _, e in sample)
        report[group] = dict(counts, shift_lower_s=lo, shift_upper_s=hi,
                             compatible=lo <= hi)
    return report


if __name__ == "__main__":
    print(json.dumps({
        "adiabatique": review(BASE / "trace.csv"),
        "h25": review(BASE / "paroi-25.csv", 25),
        "h100": review(BASE / "paroi-100.csv", 100),
        "Cc062": review(BASE.parent / "branches51/contraction.csv", contraction=True),
    }, ensure_ascii=False, indent=2))
