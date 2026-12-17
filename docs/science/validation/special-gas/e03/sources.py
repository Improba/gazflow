"""E03. Extract published measurements or generate independent HEOS targets."""
from decimal import Decimal
import csv
import hashlib
import html
import io
import json
import math
from pathlib import Path
import re
import sys

ROOT = Path(__file__).parent
VERSION = "8.1.0"
DOMAINS = {
    "Hydrogen": ((250, 275, 300, 350, 400), (100000, 1000000, 5000000, 10000000, 15000000, 21000000)),
    "CarbonDioxide": ((260, 275, 300, 320, 350), (100000, 250000, 500000, 750000, 1000000, 1100000)),
}
H2_HEADER = "temperature_k,pressure_mpa,density_kg_m3,u_relative_percent"
CO2_HEADER = "temperature_k,pressure_kpa,speed_m_s,u_m_s"


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def coordinates():
    for fluid, (temperatures, pressures) in DOMAINS.items():
        for t in temperatures:
            for p in pressures:
                yield fluid, t, p


def check_grid(grid):
    require(grid["version"] == VERSION and grid["backend"] == "HEOS", "Wrong reference")
    require(2400000 < grid["co2_psat_260k_pa"] < 2500000, "Saturation guard")
    for row, expected in zip(grid["points"], coordinates(), strict=True):
        require((row["fluid"], row["t_k"], row["p_pa"]) == expected, "Missing or shifted point")
        require(row["phase"] in ("gas", "supercritical_gas", "supercritical"), "Wrong phase")
        for key in ("density_kg_m3", "cp_j_kg_k", "speed_of_sound_m_s"):
            require(math.isfinite(row[key]) and row[key] > 0, "Invalid property")


def generate():
    import CoolProp.CoolProp as cp
    require(cp.get_global_param_string("version") == VERSION, "CoolProp version")
    grid = dict(version=VERSION, backend="HEOS", points=[],
                co2_psat_260k_pa=cp.PropsSI("P", "T", 260, "Q", 1, "HEOS::CarbonDioxide"))
    models = {fluid: cp.AbstractState("HEOS", fluid) for fluid in DOMAINS}
    labels = {cp.iphase_gas: "gas", cp.iphase_supercritical_gas: "supercritical_gas",
              cp.iphase_supercritical: "supercritical"}
    for fluid, t, p in coordinates():
        state = models[fluid]
        state.update(cp.PT_INPUTS, p, t)
        require(abs(state.p() - p) < 0.01 and abs(state.T() - t) < 1e-8, "Unexpected flash root")
        grid["points"].append(dict(fluid=fluid, t_k=t, p_pa=p, phase=labels[state.phase()],
                                   density_kg_m3=state.rhomass(), cp_j_kg_k=state.cpmass(),
                                   speed_of_sound_m_s=state.speed_sound()))
    check_grid(grid)
    return json.dumps(grid, indent=2, allow_nan=False) + "\n"


def read_rows(text, header, factor, relative=False):
    require(text.splitlines()[0] == header, "Unexpected units")
    rows = []
    for line in csv.reader(io.StringIO(text.split("\n", 1)[1])):
        t, p, value, u = map(Decimal, line)
        item = tuple(map(float, (t, p * factor, value, value * u / 100 if relative else u)))
        require(all(math.isfinite(x) and x > 0 for x in item), "Invalid measurement")
        rows.append(item)
    return rows


def read_hydrogen(text):
    return read_rows(text, H2_HEADER, 1000000, relative=True)


def read_carbon_dioxide(text):
    return read_rows(text, CO2_HEADER, 1000)


def hydrogen(article):
    require("10.1007/s10765-026-03878-5" in article, "Wrong H2 article")
    table = article.split('<table class="content"')[6].split("</table>")[0]
    rows = re.findall(r"<tr.*?>(.*?)</tr>", table, re.S)
    def clean(cell):
        return " ".join(html.unescape(re.sub("<[^>]+>", "", cell)).split())
    require(clean(rows[0]).startswith("T/K p/MPa ρexp/(kg · m−3) 102Uc(ρexp)/ρexp"), "H2 units")
    output = [H2_HEADER]
    for row in rows[1:]:
        if clean(row) == "2024 data with new sinker calibration":
            require(len(output) == 102, "Changed hydrogen campaigns")
            continue
        temperature, pressure, density, u, _ = re.findall(r"<td.*?>(.*?)</td>", row, re.S)
        output.append(",".join(map(clean, (temperature, pressure, density, u))))
    text = "\n".join(output) + "\n"
    require(len(read_hydrogen(text)) == 151, "Missing hydrogen measurements")
    return text


def carbon_dioxide(data):
    compound = data["Compound"][0]
    dataset = data["PureOrMixtureData"][0]
    component, = dataset["Component"]
    require(compound["sFormulaMolec"] == "CO2" and
            component["RegNum"]["nOrgNum"] == compound["RegNum"]["nOrgNum"] == 1, "Not CO2")
    prop, = dataset["Property"]
    name = prop["Property-MethodID"]["PropertyGroup"]["RefractionSurfaceTensionSoundSpeed"]["ePropName"]
    require(name == "Speed of sound, m/s" and prop["PropPhaseID"]["ePropPhase"] == "Gas"
            and prop["CombinedUncertainty"]["nCombUncertLevOfConfid"] == 95, "Not gas sound speed at 95%")
    variables = {x["nVarNumber"]: x["VariableID"]["VariableType"] for x in dataset["Variable"]}
    require(variables[1]["eTemperature"] == "Temperature, K"
            and variables[2]["ePressure"] == "Pressure, kPa", "Unexpected units")
    output = [CO2_HEADER]
    for point in dataset["NumValues"]:
        values = {v["nVarNumber"]: v["nVarValue"] for v in point["VariableValue"]}
        measurement, = point["PropertyValue"]
        sound = measurement["nPropValue"]
        u = measurement["CombinedUncertainty"]["nCombExpandUncertValue"]
        output.append(f"{values[1]},{values[2]},{sound},{u}")
    text = "\n".join(output) + "\n"
    require(len(read_carbon_dioxide(text)) == 74, "Missing CO2 measurements")
    return text


if __name__ == "__main__":
    if sys.argv[1:] == ["grid"]:
        sys.stdout.write(generate())
    elif len(sys.argv) == 4 and sys.argv[1] == "extract":
        for path, key in zip(sys.argv[2:], ("h2", "co2")):
            raw = Path(path).read_bytes()
            print(key, "input", hashlib.sha256(raw).hexdigest())
            content = hydrogen(raw.decode()) if key == "h2" else carbon_dioxide(json.loads(raw))
            print(key, "extract", hashlib.sha256(content.encode()).hexdigest())
            require(content == (ROOT / f"{key}.csv").read_text(), "Changed extraction")
    else:
        sys.exit("sources.py grid | sources.py extract h2.html co2.json")
