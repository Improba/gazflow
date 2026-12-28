"""Comparer les relevés bruts de deux intégrations sans interpolation temporelle."""
from pathlib import Path
import math
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "pilotage60"))
from controle import gap, require
from corridor import hourly

MAIN = ("p_309_pa", "p_677_pa", "p_source_7_pa")
POCKET = ("p_4_pa", "p_3133_pa", "p_1785_pa", "p_1758_pa", "p_987_pa")
NODES = dict(zip(MAIN, ("sink_309", "sink_677", "source_7"), strict=True))
NODES.update({k: "innode_" + k[2:-3] for k in POCKET})


def samples(day):
    fields = {}
    previous = 0.
    for step in day["steps"]:
        t = step["t_s"]
        require(t > previous, "pas non ordonnés")
        previous = t
        values = {k: step[k] for k in MAIN}
        values.update({k: step["pocket"][k] for k in POCKET})
        require(all(math.isfinite(v) and v > 0 for v in values.values()), "sonde invalide")
        if "p" in step:
            for k, node in NODES.items():
                require(step["p"][node] == values[k], "sonde incohérente")
        fields[t] = values
    return fields


def matched(a, b):
    times = sorted(a.keys() & b.keys())
    require(times and times[-1] == 86400 and any(t < 3600 for t in times), "couverture insuffisante")
    pairs = gap({t: a[t] for t in times}, {t: b[t] for t in times})
    start = [t for t in times if t <= 300]
    require(start, "aucun contrôle au démarrage")
    return dict(**pairs, dates=len(times), first_s=times[0],
                max_interval_s=max(t-u for t, u in zip(times, [0]+times)),
                dates_first_300_s=len(start),
                steps_only_left=len(a)-len(times), steps_only_right=len(b)-len(times),
                startup_pa=max(abs(a[t][k]-b[t][k]) for t in start for k in a[t]))


def front(a, b, initial, key="p_1758_pa"):
    """Excursion et premier franchissement observé de la demi-amplitude du témoin droit."""
    def trace(data):
        require(300 in data, "absence de mesure à 300 s")
        return [(0., 0.)] + [(t, p[key]-initial) for t, p in sorted(data.items()) if t <= 300]

    left, right = trace(a), trace(b)
    peak = max(right, key=lambda x: abs(x[1]))[1]

    def measure(points):
        previous = 0.
        interval = None
        for t, value in points:
            if peak and math.copysign(1, peak)*value >= abs(peak)/2:
                interval = [previous, t]
                break
            previous = t
        t, value = max(points, key=lambda x: abs(x[1]))
        return dict(peak_pa=value, peak_s=t, half_s=interval)

    x, y = measure(left), measure(right)
    u, v = x["half_s"], y["half_s"]
    return dict(probe=key, left=x, right=y, amplitude_difference_pa=x["peak_pa"]-y["peak_pa"],
                phase_interval_s=[u[0]-v[1], u[1]-v[0]] if u and v else None)


def comparison(a, b, initial=None):
    hours = gap(hourly(a, 24), hourly(b, 24))
    x, y = samples(a), samples(b)
    probes = matched(x, y)
    return dict(hourly=hours, probes=probes,
                front=front(x, y, initial) if initial is not None else None,
                passed=hours["under_5_pa"] and probes["under_5_pa"])
