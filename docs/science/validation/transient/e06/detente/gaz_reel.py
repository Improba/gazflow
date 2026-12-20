"""Étude complémentaire R21, détente centrée 1D d'azote, premier trajet uniquement."""

import hashlib
import json
import math
import statistics
from pathlib import Path

import CoolProp as cp

HERE = Path(__file__).resolve().parent


def require(test, label):
    if not test:
        raise ValueError(label)


def read(name, checksum):
    raw = (HERE / name).read_bytes()
    require(hashlib.sha256(raw).hexdigest() == checksum, name)
    return json.loads(raw)


def simpson(fn, a, b, n):
    require(n > 0 and n % 2 == 0 and a < b, "bornes ou subdivisions")
    h = (b - a) / n
    middle = math.fsum((4 if i % 2 else 2) * fn(a + h * i) for i in range(1, n))
    return (fn(a) + middle + fn(b)) * h / 3


def speed(state, p, initial, n):
    velocity = simpson(lambda x: 1 / math.prod(state(x)), p, initial, n)
    return state(p)[1] - velocity


def real(law, initial, temp):
    gas = cp.AbstractState(law, "Nitrogen")
    gas.update(cp.PT_INPUTS, initial, temp)
    entropy = gas.smass()

    def state(p):
        gas.update(cp.PSmass_INPUTS, p, entropy)
        require(
            gas.T() > gas.T_critical() and abs(gas.smass() - entropy) < 1e-4,
            "domaine ou entropie",
        )
        rho, c = gas.rhomass(), gas.speed_sound()
        require(rho > 0 and c > 0 and math.isfinite(c * rho), "état non physique")
        return rho, c

    return state


def sonic(state, initial, n):
    lo, hi = initial * 0.21, initial * 0.5
    require(
        speed(state, lo, initial, n) < 0 < speed(state, hi, initial, n),
        "racine non encadrée",
    )
    for _ in range(29):
        mid = (lo + hi) / 2
        if speed(state, mid, initial, n) > 0:
            hi = mid
        else:
            lo = mid
    return (lo + hi) / 2


def calculate():
    require(cp.__version__ == "8.1.0", "version CoolProp")
    data = read(
        "confrontation.json",
        "7175214e0d3246358c59a9db1a52a73b6313b4c2db4fb3e2364f8fb7e5e607cc",
    )
    ref = read(
        "reference.json",
        "3a7773ac9c8f5c6551ffe33800201842386dd8a50dad7ecd44576ad51efb41a8",
    )
    par = ref["inputs"]
    positions = data["positions_m"]
    x = list(positions.values())
    length = x[-1] - x[0]
    cases = data["cases"]
    require([r["drop_bar"] for r in cases] == [2, 5, 10, 15, 20], "seuils")
    results = []
    for initial in (5130000.0, 5230000.0):
        gamma = par["gamma"]
        rho = initial / (par["r_j_kg_k"] * par["temperature_k"])

        def ideal(p):
            dens = rho * (p / initial) ** (1 / gamma)
            return dens, math.sqrt(gamma * p / dens)

        for law in ("ideal", "PR", "HEOS"):
            state = (
                ideal if law == "ideal" else real(law, initial, par["temperature_k"])
            )
            head = state(initial)[1]
            pstar = sonic(state, initial, 128)
            dp = abs(pstar - sonic(state, initial, 64))
            require(dp < 1 and pstar > par["back_pa"], "sortie non vérifiée")
            if law == "ideal":
                require(
                    abs(pstar - ref["critical_pa"] * initial / par["pressure_pa"])
                    < 0.1,
                    "sortie idéale",
                )
            rows = []
            for row in cases:
                obs = row["observed"]
                t = [row["arrivals"][name]["interpolated_us"] for name in positions]
                require(abs(obs["delay_us"] - (t[-1] - t[0])) < 1e-7, "délai observé")
                require(
                    abs(
                        1e6 / statistics.linear_regression(x, t).slope
                        - obs["speed_m_s"]
                    )
                    < 1e-7,
                    "pente observée",
                )
                p = initial - row["drop_bar"] * 1e5
                require(pstar < p < initial, "pression")
                v = speed(state, p, initial, 128)
                dv = abs(v - speed(state, p, initial, 64))
                require(
                    dv < 1e-5 and (rows[-1]["speed_m_s"] if rows else head) > v > 0,
                    "vitesse non vérifiée",
                )
                require(x[-1] / v < par["length_m"] / head, "réflexion possible")
                if law == "ideal":
                    target = next(a for a in row["ideal"] if a["initial_pa"] == initial)
                    require(abs(v - target["speed_m_s"]) < 1e-6, "loi analytique")
                delay = length / v * 1e6
                low, high = obs["sensitivity_m_s"]
                rows.append(
                    dict(
                        drop_bar=row["drop_bar"],
                        speed_m_s=v,
                        delta_grid_m_s=dv,
                        delay_us=delay,
                        error_us=delay - obs["delay_us"],
                        error_m_s=v - obs["speed_m_s"],
                        in_range=low <= v <= high,
                    )
                )
            results.append(
                dict(
                    law=law,
                    initial_pa=initial,
                    head_m_s=head,
                    critical_pa=pstar,
                    delta_critical_pa=dp,
                    rows=rows,
                    mean_absolute_delay_error_us=statistics.mean(
                        abs(a["error_us"]) for a in rows
                    ),
                    mean_absolute_speed_error_m_s=statistics.mean(
                        abs(a["error_m_s"]) for a in rows
                    ),
                )
            )
    return dict(
        case="SINTEF 11, sensibilité exploratoire, premier trajet",
        coolprop=cp.__version__,
        results=results,
    )


if __name__ == "__main__":
    print(json.dumps(calculate(), ensure_ascii=False, indent=2, allow_nan=False))
