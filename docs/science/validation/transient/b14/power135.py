"""Borne analytique de puissance en compression, sans simulation ni loi de substitution."""
from fractions import Fraction as F
from hashlib import sha256
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

FILES = {
    "GasLib-135.cs": "712063f5800dfd26a801d41c4a969aaca6fe97791a9e46b961a35c3df46ceb71",
    "GasLib-135.net": "bdc83a37183a2bb737b5799951f74ce429d0d1fb64ddaff88ca28546c6f058e7",
}
# Hypothèses du banc B14. Aucun débit de nomination n'intervient dans la preuve.
T, RN, TN, PN = F("288.15"), F("0.785"), F("273.15"), 101325


def require(ok, label):
    if not ok:
        raise ValueError(label)


def value(node, name, unit=None):
    child, = node.findall("{*}" + name)
    require(child.get("unit") == unit, name)
    return F(child.attrib["value"])


def coefficients(node, prefix, count=3):
    return tuple(value(node, f"{prefix}_coeff_{i}") for i in range(1, count+1))


def line(c, x):
    return c[0] + x*(c[1] + x*c[2])


def check_axis(c, points):
    # La seconde lecture, en tr/min, doit être contredite par chaque point.
    q_error = max(abs(line(c,q)-h) for q,n,h in points)
    n_error = min(abs(line(c,n)-h) for q,n,h in points)
    require(q_error < F("1e-8") and n_error > 1, "abscisse des limites non confirmée")
    return dict(points=len(points), max_error_flow_kj_kg=float(q_error),
                min_error_rpm_kj_kg=float(n_error))


def minimum_qh(head, surge, choke, nmin, low, high):
    # Forme exacte H(n,Q) = b*n + (g + h*n)*Q², croissante en n.
    a,b,c,d,e,f,g,h,i = head
    require(0 < low < high and nmin > 0 and a == c == d == e == f == i == 0
            and b > 0 and h >= 0 and g + h*nmin < 0, "carte non couverte")
    require(surge[1] > 0 and choke[1] > 0 and surge[2] == choke[2] == 0,
            "bords non couverts")

    def h0(q):
        return b*nmin + (g + h*nmin)*q*q

    # Q ≤ low est exclu. Q H0 est concave entre les coupures.
    # Pour Q ≥ high, Q C est croissant car C est positive et croissante.
    require(h0(low) > line(surge,low), "pompage insuffisant pour exclure les petits débits")
    require(h0(high) > 0 and line(choke,high) > 0, "coupure non probante")
    return min(low*h0(low), high*h0(high), high*line(choke,high))


def input_power(rate):
    require(rate[0] > 0 and rate[1:] == (0,0), "consommation non constante")
    return 1000*rate[0]


def shaft_bound(qh, density):
    require(qh > 0 and density > 0, "borne non positive")
    return 1000*qh*density  # Q en m³/s, H en kJ/kg, rendement au plus un.


def points(group):
    return [(value(e,"volumetricFlowrate","m_cube_per_s"),value(e,"speed","per_min"),
             value(e,"adiabaticHead","kJ_per_kg")) for e in group.findall("{*}measurement")]


def inspect(folder):
    roots = {}
    for name, digest in FILES.items():
        data = (folder/name).read_bytes()
        require(sha256(data).hexdigest() == digest, name)
        roots[name] = ET.fromstring(data)
    links = {e.attrib["id"]:e for e in roots["GasLib-135.net"].findall(".//{*}compressorStation")}
    stations = roots["GasLib-135.cs"].findall("{*}compressorStation")
    require(len(stations) == len(links) == 29 and {s.get("id") for s in stations} == links.keys(),
            "liaison réseau / catalogue")
    common = None
    for station in stations:
        port = links[station.attrib["id"]]
        compressor, = station.find("{*}compressors")
        drive, = station.find("{*}drives")
        config, = station.find("{*}configurations")
        stage, = config
        machine, = stage
        require(compressor.tag.endswith("}turboCompressor") and drive.tag.endswith("}gasTurbine")
                and compressor.get("drive") == drive.get("id")
                and machine.get("id") == compressor.get("id"), "chaîne de puissance")
        require(drive.find("{*}specificEnergyConsumptionMeasurements") is None,
                "consommation mesurée disponible")
        require(value(port,"dragFactorIn") == 0 and port.find("{*}pressureLossIn") is None,
                "pertes amont")
        pmin = value(port,"pressureInMin","bar")*100000
        nmin = value(compressor,"speedMin","per_min")
        head = coefficients(compressor,"n_isoline",9)
        surge = coefficients(compressor,"surgeline")
        choke = coefficients(compressor,"chokeline")
        rate = coefficients(drive,"energy_rate_fun")
        groups = compressor.find("{*}characteristicDiagramMeasurements")
        chart = [(F(group.attrib["value"]),points(group)) for group in groups]
        surge_points = points(compressor.find("{*}surgelineMeasurements"))
        choke_eta = value(compressor,"efficiencyOfChokeline")
        choke_points, = [pts for eta,pts in chart if eta == choke_eta]
        signature = (pmin,nmin,head,surge,choke,rate,chart,surge_points,choke_points)
        if common is None:
            common = signature
        require(common == signature, "stations différentes")

    low, high = F("0.1889"), F("1.8")
    qh = minimum_qh(head,surge,choke,nmin,low,high)
    density = RN * pmin/PN * TN/T
    power = shaft_bound(qh,density)
    fuel = input_power(rate)
    # Autre témoin, ponctuel. Aucun ajustement de courbe ni rendement supposé.
    point_power = []
    for eta, group in chart:
        require(0 < eta <= 1, "rendement de carte")
        point_power.extend(shaft_bound(q*h,density)/eta for q,n,h in group)
    require(len(point_power) == 72 and len(surge_points) == len(choke_points) == 9,
            "couverture des points")
    return dict(inputs=FILES, stations=len(links), distinct_charts_used=1,
                assumptions=dict(temperature_k=float(T), normal_kg_m3=float(RN),
                                 normal_pa=PN, normal_k=float(TN), recycle=False, eos="ideal"),
                surge=check_axis(surge,surge_points), choke=check_axis(choke,choke_points),
                pressure_in_min_pa=int(pmin), speed_min_rpm=int(nmin),
                cuts_m3_s=[float(low),float(high)], min_density_kg_m3=float(density),
                qh_lower_bound=float(qh), input_w=float(fuel),
                shaft_lower_bound_w=float(power), shaft_floor_w=int(power),
                density_ceiling_if_power_balanced_kg_m3=float(fuel/(1000*qh)),
                chart_points=len(point_power), chart_point_min_w=float(min(point_power)),
                excluded=power > fuel)


if __name__ == "__main__":
    result = inspect(Path(sys.argv[1]))
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if result["excluded"] else 2)
