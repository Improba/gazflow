"""E08, comparaison nominale de Bukacek aux deux archives ThermoML scellées."""

from argparse import ArgumentParser
from hashlib import sha256
import json
from math import exp, isclose
from pathlib import Path
from statistics import mean

FROST = "10.1021/je400684k"
FONSECA = "10.1016/j.fluid.2012.05.024"
SHA = {
    FROST: "a78159d0ab6cfbadebb4028c590dffff5ccdf0acba9e4938bbcbc62379b9fe4a",
    FONSECA: "eafb565620748dda3587c62001dacfb6243ed57ab1a1a5ed3f4a4a5dae6e6b29",
}
PSI = 0.45359237 * 9.80665 / 0.0254**2  # Pa
T_MIN = 273.15 + (60 - 32) / 1.8
T_MAX = 273.15 + (460 - 32) / 1.8
P_MIN, P_MAX = 15 * PSI, 10000 * PSI
# mg/m³ normal sec par lb d'eau / million de pieds cubes standard secs.
DRY_FACTOR = (0.45359237 / 0.3048**3) * (101325 / (14.7 * PSI)) * (T_MIN / 273.15)
NORMAL_SCALE = 18015.3 * 101325 / (8.31446261815324 * 273.15)


def psat(t):
    """Pression de vapeur de l'eau en Pa, IAPWS SR1-86(1992), équation 1."""
    if not 273.16 <= t <= 647.096:
        raise ValueError("température IAPWS")
    x = 1 - t / 647.096
    series = (-7.85951783*x + 1.84408259*x**1.5 - 11.7866497*x**3
              + 22.6807411*x**3.5 - 15.9618719*x**4 + 1.80122502*x**7.5)
    return 22064000 * exp(647.096 / t * series)


def saturation(t, p):
    """lb/MMcf selon Carroll (5, 6), à T en K et P absolue en Pa."""
    if not (T_MIN <= t <= T_MAX and P_MIN <= p <= P_MAX):
        raise ValueError("domaine Bukacek")
    f = (t - 273.15) * 1.8 + 32
    w = 47484 * psat(t) / p + 10**(6.69449 - 3083.87 / (459.6 + f))
    if not 0 < w < 47484:
        raise ValueError("fraction calculée non physique")
    return w


def invert(p, target):
    if not 0 < target < 47484:
        raise ValueError("teneur")
    a, b = T_MIN, 340.0
    if not saturation(a, p) <= target <= saturation(b, p):
        return None
    for _ in range(40):
        middle = (a + b) / 2
        if saturation(middle, p) < target:
            a = middle
        else:
            b = middle
    result = (a + b) / 2
    if not isclose(saturation(result, p), target, rel_tol=1e-10):
        raise ArithmeticError("résidu Bukacek")
    return result


def source(folder, doi):
    raw = (folder / (doi.split("/")[1] + ".json")).read_bytes()
    if sha256(raw).hexdigest() != SHA[doi]:
        raise ValueError("empreinte ThermoML")
    return json.loads(raw)["PureOrMixtureData"]


def table(dataset):
    temp, = (v["nVarNumber"] for v in dataset["Variable"]
             if "eTemperature" in v["VariableID"]["VariableType"])
    data = {}
    for i, row in enumerate(dataset["NumValues"], 1):
        values = {v["nVarNumber"]: v["nVarValue"] for v in row["VariableValue"]}
        key = values.pop(temp), *values.values()
        prop, = row["PropertyValue"]
        if len(key) != 2 or key in data:
            raise ValueError("clé ThermoML")
        data[key] = (i, prop["nPropValue"])
    return data


def errors(values):
    if not values:
        return dict(count=0)
    return dict(count=len(values), bias=round(mean(values), 5),
                mae=round(mean(map(abs, values)), 5),
                maximum_abs=round(max(map(abs, values)), 5))


def compare(rows):
    relative, delta, shifts = [], [], []
    for t, kpa, y in rows:
        p = kpa * 1000
        if not 0 < y < 1:
            raise ValueError("fraction mesurée")
        if not (T_MIN <= t <= T_MAX and P_MIN <= p <= P_MAX):
            continue
        target = 47484 * y
        relative.append(100 * (saturation(t, p) / target - 1))
        root = invert(p, target)
        if root is not None:
            delta.append(root - t)
            dry = invert(p, NORMAL_SCALE * y / (1 - y) / DRY_FACTOR)
            if dry is not None:
                shifts.append(abs(dry - root))
    return dict(total=len(rows), outside=len(rows) - len(relative),
                content_percent=errors(relative), unbracketed=len(relative) - len(delta),
                temperature_k=errors(delta), dry_pairs=len(shifts),
                max_dry_shift_k=round(max(shifts), 5) if shifts else None)


def records(folder):
    frost = source(folder, FROST)
    pressures, humidities = map(table, frost[:2])
    direct = table(source(folder, FONSECA)[1])
    missing = [humidities[k][0] for k in humidities.keys() - pressures.keys()]
    if (len(pressures), len(humidities), missing, len(direct)) != (22, 23, [22], 6):
        raise ValueError("jointure ThermoML")
    return dict(frost=[(k[0], p, humidities[k][1]) for k, (_, p) in pressures.items()],
                fonseca=[(t, p, y) for (t, y), (_, p) in direct.items()])


def calculate(folder):
    return {key: compare(rows) for key, rows in records(folder).items()}


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    print(json.dumps(calculate(parser.parse_args().folder), indent=2, allow_nan=False))
