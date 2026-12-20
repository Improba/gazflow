"""Lecture scellée des deux séries ThermoML et confrontation en température."""

from argparse import ArgumentParser
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
from statistics import mean

from rosee import LiquidDew, content, positive, require

FROST = "10.1021/je400684k"
FONSECA = "10.1016/j.fluid.2012.05.024"
SHA = {
    FROST: "a78159d0ab6cfbadebb4028c590dffff5ccdf0acba9e4938bbcbc62379b9fe4a",
    FONSECA: "eafb565620748dda3587c62001dacfb6243ed57ab1a1a5ed3f4a4a5dae6e6b29",
}


def source(folder, doi):
    raw = (folder / (doi.split("/")[1] + ".json")).read_bytes()
    require(sha256(raw).hexdigest() == SHA[doi], "empreinte ThermoML")
    data = json.loads(raw)
    require(data["Citation"]["sDOI"] == doi, "DOI")
    names = {c["RegNum"]["nOrgNum"]: c["sCommonName"][0] for c in data["Compound"]}
    require(names[1] == "methane" and names[2] == "water", "composants")
    return data["PureOrMixtureData"]


def table(dataset, number, phase, component, value_phase, pressure):
    require(dataset["nPureOrMixtureDataNumber"] == number and
            [c["RegNum"]["nOrgNum"] for c in dataset["Component"]] == [1, 2] and
            {s["ePhase"] for s in dataset["PhaseID"]} == {"Gas", "Liquid"},
            "table ou phases")
    prop, = dataset["Property"]
    method = prop["Property-MethodID"]
    group = method["PropertyGroup"]
    if pressure:
        require(group["VaporPBoilingTAzeotropTandP"]["ePropName"] ==
                "Vapor or sublimation pressure, kPa", "pression")
    else:
        require(group["CompositionAtPhaseEquilibrium"]["ePropName"] == "Mole fraction"
                and method["RegNum"]["nOrgNum"] == 2, "fraction d'eau")
    require(prop["PropPhaseID"]["ePropPhase"] == value_phase and
            prop["CombinedUncertainty"]["nCombUncertLevOfConfid"] == 95, "propriété")
    ids = {}
    for v in dataset["Variable"]:
        require(v["VarPhaseID"]["eVarPhase"] == phase, "phase de variable")
        var = v["VariableID"]
        kind = var["VariableType"]
        if kind.get("eTemperature") == "Temperature, K":
            ids["T"] = v["nVarNumber"]
        else:
            require(kind["eComponentComposition"] == "Mole fraction" and
                    var["RegNum"]["nOrgNum"] == component, "composition")
            ids["x"] = v["nVarNumber"]
    return keyed(dataset["NumValues"], ids)


def keyed(rows, ids):
    result = {}
    for i, row in enumerate(rows, 1):
        variables = {v["nVarNumber"]: v["nVarValue"] for v in row["VariableValue"]}
        key = variables[ids["T"]], variables[ids["x"]]
        prop, = row["PropertyValue"]
        value = prop["nPropValue"]
        uncertainty = prop["CombinedUncertainty"]["nCombExpandUncertValue"]
        require(key not in result and all(map(positive, (*key, value, uncertainty))),
                "doublon ou valeur incompatible")
        result[key] = i, value, uncertainty
    return result


def compare(model, t, p, dp, y, dy):
    def invert(pressure_kpa, mole_fraction):
        return model.temperature(pressure_kpa * 1000, content(mole_fraction))

    nominal = invert(p, y)
    require(nominal is not None, "point nominal non encadré")
    scenarios = [invert(q, f) for q, f in product((p - dp, p, p + dp),
                                                 (y - dy, y, y + dy) if dy else (y,))]
    if None in scenarios:
        return nominal - t, None
    return nominal - t, min(scenarios) <= t <= max(scenarios)


def summary(rows):
    errors = [error for error, _ in rows]
    return dict(count=len(rows), bias_k=round(mean(errors), 5),
                mae_k=round(mean(map(abs, errors)), 5),
                maximum_abs_k=round(max(map(abs, errors)), 5),
                in_sensitivity=sum(inside is True for _, inside in rows),
                incomplete=sum(inside is None for _, inside in rows))


def calculate(folder):
    frost = source(folder, FROST)
    fonseca = source(folder, FONSECA)
    pressures = table(frost[0], 1, "Liquid", 1, "Liquid", True)
    humidities = table(frost[1], 2, "Liquid", 1, "Gas", False)
    direct = table(fonseca[1], 2, "Gas", 2, "Gas", True)
    require(pressures.keys() <= humidities.keys(), "pression sans teneur")
    missing = [humidities[key][0] for key in humidities.keys() - pressures.keys()]
    model = LiquidDew()
    cold, warm = [], []
    for key, (_, p, dp) in pressures.items():
        t, _ = key
        _, y, dy = humidities[key]
        target = cold if t <= 284.01 else warm
        target.append(compare(model, t, p, dp, y, dy))
    other = [compare(model, t, p, dp, y, None)
             for (t, y), (_, p, dp) in direct.items()]
    return dict(sha256=SHA, frost_unmatched_gas_rows=sorted(missing),
                frost=summary(cold + warm), frost_up_to_284_01_k=summary(cold),
                frost_above_284_01_k=summary(warm), fonseca=summary(other))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    print(json.dumps(calculate(parser.parse_args().folder), indent=2, allow_nan=False))
