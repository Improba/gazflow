"""Ordre de grandeur du candidat 11. États statiques idéaux, sans pertes ni stockage."""

import hashlib
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET


def catalogue(path):
    case = Path(__file__).resolve().parents[2] / "stations/v4_gasmodels_gaslib135/case.json"
    hashes = json.loads(case.read_text(encoding="utf-8"))["input"]["gaslib"]["source_sha256"]
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != hashes["GasLib-135.cs"]:
        raise ValueError("Catalogue GasLib-135 différent")
    root = ET.fromstring(data)
    station, = [e for e in root.iter() if e.get("id") == "compressorStation_2"]
    compressor, = [e for e in station.iter() if e.get("id") == "compressor_2" and e.get("drive")]
    drive, = [e for e in station.iter() if e.get("id") == compressor.get("drive")]
    return {e.tag.split("}")[-1]: float(e.get("value"))
            for parent in (compressor, drive) for e in parent if e.get("value")}


def estimate(k, ratio):
    # Le bilan global détermine source_4. On soustrait ensuite le retrait de sink_71.
    flow = .4 * (100. + 863.5 * (ratio - 1.) - 40. * .785 / 3.6 * ratio)
    rt = 101325. / (273.15 * .785) * 288.15
    volume = flow * rt / 5e6
    head = 1.3 / .3 * rt * ((61 / 50) ** (.3 / 1.3) - 1.) / 1e3  # kJ/kg

    def polynomial(name, x, y, terms=9):
        return sum(k[f"{name}_coeff_{i+1}"] * x ** (i % 3) * y ** (i // 3) for i in range(terms))

    # La carte considérée est affine en vitesse à débit fixé.
    if any(k[f"n_isoline_coeff_{i}"] for i in (3, 6, 9)):
        raise ValueError("Carte de hauteur non affine en vitesse")
    intercept = polynomial("n_isoline", 0., volume)
    rpm = (head - intercept) / (polynomial("n_isoline", 1., volume) - intercept)
    efficiency = polynomial("eta_ad_isoline", rpm, volume)
    shaft_kw = flow * head / efficiency
    capacity_kw = polynomial("power_fun", rpm, 15.)
    public_w = 1000. * polynomial("energy_rate_fun", shaft_kw, 0., 3)
    synthetic_fuel = 3. * shaft_kw * 1000. / 50e6
    return (ratio, flow, volume, head, rpm, efficiency, shaft_kw, capacity_kw, public_w, synthetic_fuel)


if __name__ == "__main__":
    coefficients = catalogue(Path(sys.argv[1]))
    print("ratio flow_kg_s Q_m3_s H_kJ_kg rpm eta shaft_kW capacity_kW public_W synthetic_fuel_kg_s")
    for modulation in (1., 1.01, 1.03, .99):
        print(*(f"{v:.6f}" for v in estimate(coefficients, modulation)))
