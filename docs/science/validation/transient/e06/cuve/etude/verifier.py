"""Rejouer les temps de passage via la CLI et une quadrature indépendante en pression."""
import json
import math
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from compare import readings, require

AIR = json.loads((HERE / "air.json").read_text())


def scale(s):
    sound = math.sqrt(s["gamma"] * s["gas_constant_j_kg_k"] * s["temperature_k"])
    return s["volume_m3"] / (s["area_m2"] * sound)


def reference(gamma, back, target, n, panels):
    # x = m/m0 = u^(1/n), u = p/p0. Integrate dx/(q*tau/m0) with u increasing.
    d = (gamma - 1) / 2
    critical = back * (1 + d) ** (gamma / (gamma - 1))

    def density(u):
        mach = min(1., math.sqrt(((u / back) ** ((gamma - 1) / gamma) - 1) / d))
        temp = u ** (1 - 1 / n)
        flux = u / math.sqrt(temp) * mach / (1 + d * mach**2) ** ((gamma + 1) / (4 * d))
        return u ** (1 / n - 1) / (n * flux)

    def integrate(lo, hi):
        h = (hi - lo) / panels
        inner = math.fsum((4 if j % 2 else 2) * density(lo + j*h) for j in range(1, panels))
        return (density(lo) + density(hi) + inner) * h / 3

    if target < critical < 1:
        return integrate(target, critical) + integrate(critical, 1)
    return integrate(target, 1.)


def run(binary, request):
    raw = subprocess.check_output([binary, "vessel", "-"], input=json.dumps(request).encode())
    data = json.loads(raw)
    require(data["method"] == "isolated_vessel_comparison/v1", "modèle")
    p0, v = request["pressure_pa_abs"], request["volume_m3"]
    for model in ["adiabatic", "isothermal"]:
        rows = data[model]["samples"]
        require(len(rows) == 121, "série tronquée")
        p = p0
        for j, row in enumerate(rows):
            require(math.isclose(row["time_s"], j * request["duration_s"]/120), "temps")
            require(request["back_pressure_pa_abs"] <= row["pressure_pa_abs"] <= p, "pression")
            p = row["pressure_pa_abs"]
            m = p * v / (request["gas_constant_j_kg_k"] * row["temperature_k"])
            require(math.isclose(m+row["discharged_mass_kg"], data["initial_mass_kg"], rel_tol=1e-11), "masse")
            heat = v*(p0-p) if model == "isothermal" else 0
            require(math.isclose(heat, row["wall_heat_j"], abs_tol=1e-8, rel_tol=1e-11), "chaleur")
    return data


def numerical(binary):
    errors, changes = [], []
    for g in [1.1, 1.4, 5/3]:
        for b in [.1, .7]:
            for f in [.2, .5, .9]:
                u = 1 - f * (1-b)
                s = dict(AIR, gamma=g, back_pressure_pa_abs=b*1e6, target_pa_abs=u*1e6)
                s["duration_s"] = 10*scale(s)
                curves = run(binary, s)
                for model, n in [("adiabatic", g), ("isothermal", 1.)]:
                    prediction = curves[model]["target_s"] / scale(s)
                    ref = reference(g, b, u, n, 8192)
                    errors.append(abs(ref-prediction))
                    changes.append(abs(ref-reference(g, b, u, n, 4096)))
    require(max(changes) < 1e-9 and max(errors) < 1e-7, (max(changes), max(errors)))
    return dict(passages=len(errors), ecart_max=max(errors), variation_simpson=max(changes))


def readings_check(binary, key, v, diameter, b):
    data = readings(json.loads((HERE.parent/"points.json").read_text())[key])
    s = dict(AIR, volume_m3=v, area_m2=math.pi*(diameter/2)**2, back_pressure_pa_abs=b*1e6)
    s["duration_s"] = 6 * scale(s)
    rows = []
    for u in [.8, .6, .4, .25, .15]:
        lo = max((max(0., t-.162) for t, p in data if p-.0115 > u), default=None)
        hi = min((t+.162 for t, p in data if p+.0115 < u), default=None)
        curves = run(binary, dict(s, target_pa_abs=u*1e6))
        usable = lo is not None and hi is not None and lo <= hi
        row = dict(cible=u, debut=lo, fin=hi, exploitable=usable)
        for k in ["adiabatic", "isothermal"]:
            t = curves[k]["target_s"]
            tau = t/scale(s) if t is not None else None
            row[k] = dict(tau=tau, compatible=lo <= tau <= hi if usable and tau is not None else None)
        rows.append(row)
    return rows


if __name__ == "__main__":
    exe = Path(sys.argv[1]).resolve(strict=True)
    results = dict(numerique=numerical(exe),
                   rapide=readings_check(exe, "fast", .00492, .00636, .085),
                   lente=readings_check(exe, "slow", .0291, .00163, .093))
    print(json.dumps(results, ensure_ascii=False, indent=2, allow_nan=False))
    if "--check" in sys.argv[2:]:
        archived = json.loads((HERE / "mesures.json").read_text())
        for case in ["rapide", "lente"]:
            for actual, expected in zip(results[case], archived[case], strict=True):
                for key in ["cible", "debut", "fin", "exploitable"]:
                    require(actual[key] == expected[key], (case, key))
                for model in ["adiabatic", "isothermal"]:
                    require(actual[model]["compatible"] == expected[model]["compatible"], (case, model))
                    require(abs(actual[model]["tau"]-expected[model]["tau"]) < 1e-7, (case, model))
