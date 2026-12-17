"""Local prediction at synchronous extrema of the original B14 GasLib-40 studies."""
import argparse
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import re
from typing import NamedTuple
from xml.etree import ElementTree

STATION = "compressorStation_4"
RT = 101325 * 288.15 / (273.15 * .785)  # J/kg, B14 ideal gas at suction
LHV = 50000.  # kJ/kg
NETWORK = "21bbca5c4da58dc920ce2e00a051ce7deef2d1fd1bafa348f884652a6674ad66"
SCHEDULES = {
    "nominal": "dc747866e3315db9a22aeb29fa12c383ee6e49a0ea539927878ab3bd3910d57e",
    "peak": "1191d707356a4c5f742b4ad994306d7dd49c79c2b931f365b59a80bfa1718166",
    "outage": "7713606ae30d0b22aa1494f7e82a284afd773d430fde734971e486b239db2c44",
}
FILES = {
    "net": "2ec2df95185eb26a91d588b2f133af95e620ee0399f8823cebdb86a1723c5b5b",
    "cs": "be431d8db8044906cab961d7de0836ceeca2aa442bcfa51d3ed09615439a1d86",
    "scn": "e21134e1bc9481d17f58a1af1b0b4a4f2551ffba0d6297411f5e6ac6a0bee56c",
}


class Map(NamedTuple):
    supply: float
    head: tuple
    eta: tuple
    energy: tuple
    pmax: float
    surge: tuple
    choke: tuple


def require(ok, message):
    if not ok:
        raise ValueError(message)


def poly(c, x):
    return fsum(v*x**i for i, v in enumerate(c))


def read_maps(folder):
    def xml(ext):
        data = (folder/f"GasLib-40.{ext}").read_bytes()
        require(sha256(data).hexdigest() == FILES[ext], f"Source différente ({ext})")
        return ElementTree.fromstring(data)

    edges = [e for e in xml("net").iter() if "source_3" in (e.get("from"), e.get("to"))]
    require(len(edges) == 1 and edges[0].get("id") == STATION
            and edges[0].get("fuelGasVertex") == "source_3", "Branche d’alimentation différente")
    group = xml("cs").find(f".//*[@id='{STATION}']")
    entry = xml("scn").find(".//*[@id='source_3']/{*}flow")
    require(entry.get("unit") == "1000m_cube_per_hour", "Unité de débit différente")
    supply = float(entry.get("value")) * .4 * .785 / 3.6

    def quadratic(prefix, rpm=None):
        values = tuple(float(group.find(f".//{{*}}{prefix}_coeff_{i}").get("value"))
                       for i in range(1, 4 if rpm is None else 10))
        if rpm is None:
            return values
        return tuple(poly(values[j:j+3], rpm) for j in (0, 3, 6))

    return Map(supply, quadratic("n_isoline", 7000), quadratic("eta_ad_isoline", 7000),
               quadratic("energy_rate_fun"), poly(quadratic("power_fun", 7000), 15.),
               quadratic("surgeline"), quadratic("chokeline"))


def envelope(m, pmin, pmax):
    """Conservative bounds over all pressures in this interval, without time interpolation."""
    require(3101325 <= pmin <= pmax <= 8101325, "Aspiration hors domaine")
    # Fuel is bounded by the monotone turbine curve at its rated shaft power.
    require(m.pmax > 0 and min(m.energy) >= 0 and m.energy[1] >= 1,
            "Courbe de turbine incompatible")
    hi = poly(m.energy, m.pmax)/LHV
    require(0 < hi < m.supply, "Prélèvement incompatible")
    a, b = (m.supply-hi)*RT/pmax, m.supply*RT/pmin

    def bounds(c):
        q = [a, b]
        if c[2] and a < (v := -c[1]/(2*c[2])) < b:
            q.append(v)
        values = [poly(c, x) for x in q]
        return min(values), max(values), max(abs(c[1]+2*c[2]*x) for x in (a, b))

    hmin, hmax, dh = bounds(m.head)
    emin, emax, de = bounds(m.eta)
    require(hmin > 0 and 0 < emin <= emax <= 1, "Hauteur ou rendement hors domaine")
    # Bound |d b(P(m_in-f)) / df| / LHV over the complete fuel bracket.
    d_power = (hmax + b*dh)/emin + b*hmax*de/emin**2
    d_energy = m.energy[1] + 2*m.energy[2]*m.supply*hmax/emin
    require(d_power*d_energy < LHV, "Unicité du point non établie")
    surge = bounds(tuple(x-y for x, y in zip(m.surge, m.head, strict=True)))[0]
    choke = bounds(tuple(x-y for x, y in zip(m.head, m.choke, strict=True)))[0]
    reserve = m.pmax - m.supply*hmax/emin
    upper = pmax * (1 + 1000*hmax*(3/13)/RT)**(13/3)
    require(min(surge, choke, reserve) > 0 and upper <= 7101325,
            "Marge sur tout l’intervalle non établie")
    return dict(suction_pa=[pmin, pmax], fuel_limit_kg_s=hi, contraction_bound=d_power*d_energy/LHV,
                surge_kj_kg_at_least=surge, choke_kj_kg_at_least=choke,
                reserve_kw_at_least=reserve, discharge_pa_at_most=upper)


def station(m, inlet_pa):
    lo, hi = 0., envelope(m, inlet_pa, inlet_pa)["fuel_limit_kg_s"]

    def power(f):
        q = (m.supply-f)*RT/inlet_pa
        return (m.supply-f)*poly(m.head, q)/poly(m.eta, q)

    def residual(f):
        return f - poly(m.energy, power(f))/LHV

    require(residual(lo) <= 0 <= residual(hi), "Puissance insuffisante")
    for _ in range(55):
        f = (lo+hi)/2
        if residual(f) < 0:
            lo = f
        else:
            hi = f
    fuel = (lo+hi)/2
    q = (m.supply-fuel)*RT/inlet_pa
    h = poly(m.head, q)
    require(poly(m.choke, q) < h < poly(m.surge, q), "Hors carte")
    require(0 < power(fuel) <= min(fuel*LHV, m.pmax), "Turbine hors limites")
    outlet = inlet_pa * (1 + 1000*h*(3/13)/RT)**(13/3)
    require(outlet <= 7101325, "Refoulement hors domaine")
    return outlet, fuel, m.supply-fuel, m.pmax-power(fuel)


def check_point(row, side, maps):
    # Both nodes have the same absolute limits, 1.01325 and 81.01325 bar.
    limit, sign, opposite = (101325., 1, "max") if side == "min" else (8101325., -1, "min")
    p, t = row["margins"][f"source_3/{side}_pa"]
    out, t2 = row["margins"][f"innode_4/{side}_pa"]
    station_data = row["balance"]["stations"][STATION]
    fuel = station_data["fuel_kg_s"][side]
    delivered = station_data["outlet_kg_s"][opposite]
    require(0 < t <= 86400 and t == t2 == fuel["time_s"] == delivered["time_s"],
            "Extrema non simultanés")
    inlet = limit + sign*p
    predicted, f, q, reserve = station(maps, inlet)
    dp = predicted - (limit + sign*out)
    df, dq = f - fuel["value"], q - delivered["value"]
    require(abs(dp) <= 1 and abs(df) <= 1e-6 and abs(dq) <= 1e-6,
            f"Écart à {t} s ({dp} Pa, {df} et {dq} kg/s)")
    return dict(extremum=side, time_s=t, suction_pa=inlet, predicted_pa=predicted,
                predicted_fuel_kg_s=f, predicted_outlet_kg_s=q, reserve_kw=reserve,
                delta_pa=dp, delta_fuel_kg_s=df, delta_outlet_kg_s=dq)


def verify(log, folder):
    maps = read_maps(folder)
    points = {}
    for line in log.open(encoding="utf-8"):
        found = re.match(r"^(?:test [^ ]+ \.\.\. )?B14(?:-BIS)? (\{.*\})$", line)
        if not found or (row := json.loads(found[1]))["size"] != 40:
            continue
        v, stamp, balance = row["variant"], row["stamp"], row["balance"]
        require(v in SCHEDULES and v not in points and stamp["network_sha256"] == NETWORK
                and stamp["boundaries_sha256"] == SCHEDULES[v]
                and stamp["model_options"]["eos"] == "ideal_gas", "Étude incompatible")
        st = balance["stations"][STATION]
        require(balance["accepted_steps"] == 288 and balance["last_accepted_time_s"] == 86400
                and st["modes"] == {"compression": 288}
                and any(k["equation"] == "setpoint" and k["active_steps"] == 288
                        for k in st["margins"]), "Journée ou commande incomplète")
        for field in ("outlet_kg_s", "fuel_kg_s"):
            require(st[field]["coverage"] == dict(complete=288, partial=0, missing=0),
                    "Couverture incomplète")
        low, high = (check_point(row, side, maps) for side in ("min", "max"))
        require(low["time_s"] != high["time_s"], "Extrema non distincts")
        points[v] = dict(points=[low, high],
                         envelope=envelope(maps, low["suction_pa"], high["suction_pa"]))
    require(points.keys() == SCHEDULES.keys(), "Trois variantes requises")
    return points


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("gaslib", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.log, args.gaslib), indent=2, allow_nan=False))
    except (ValueError, KeyError, TypeError, OSError, AttributeError) as err:
        parser.exit(1, f"Contrôle local refusé ({err})\n")
