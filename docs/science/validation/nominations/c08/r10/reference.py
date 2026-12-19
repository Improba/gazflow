"""Independent R10 pressure inversion on two horizontal pipes at a common drop."""
from hashlib import sha256
import json
from math import exp, log10, pi, sqrt
from pathlib import Path

HERE = Path(__file__).parent
CASE = (HERE.parent / "cas-r10.json").read_bytes()
if sha256(CASE).hexdigest() != "71f670b10dfe497fe5d1f81286c3445cab752e32a3715efc66f6a6bbb81b5658":
    raise ValueError("R10 geometry changed")
raw = json.loads(CASE)
P0, D, T = raw["entry_pressure_pa_abs"], raw["diameter_m"], raw["gas_temperature_k"]
A, RT = pi*D**2/4, 8.31446261815324*T/0.01604246
LAWS = ("colebrook_white", "nikuradse")
FLOORS = (4800000, 4999000)
OUTAGES = (None, "a", "b")
GRID = 40
MASS, PRESSURE = 1e-8, 0.01


def flows(p, law, pipes):
    # LGE at the spatial average of a linear p² profile, in Rankine and g/cm³.
    t, m = 1.8*T, 16.04246
    rho = (2/3)*(P0+p-P0*p/(P0+p))/(RT*1000)
    x = 3.448 + 986.4/t + 0.01009*m
    k = (9.379+0.01607*m)*t**1.5/(209.2+19.26*m+t)
    mu = 1e-7*k*exp(x*rho**(2.447-0.2224*x))
    result = {}
    for key, pipe in pipes.items():
        # y = q sqrt(lambda), so 1/(Re sqrt(lambda)) is known without iterating on lambda.
        y = A*sqrt((P0-p)*(P0+p)*D/(RT*pipe["length_m"]))
        term = 2.51*pi*D*mu/(4*y) if law == LAWS[0] else 0
        result[key] = -2*y*log10(raw["roughness_m"]/(3.7*D)+term)
        if 4*result[key]/(pi*D*mu) < 4000:
            raise ValueError("outside turbulent domain")
    return result


def point(q, law, pipes):
    low, high = 4000000., float(P0)
    for _ in range(48):
        p = (low+high)/2
        if sum(flows(p,law,pipes).values()) < q:
            high = p
        else:
            low = p
    values = flows(p,law,pipes)
    if abs(sum(values.values())-q) > MASS:
        raise ValueError("root not bracketed")
    return dict(q=q, p=p, flows=values)


def predict(law,floor,outage):
    pipes = {k:v for k,v in raw["original"].items() if k != outage}
    caps = {k:v["maximum_flow_kg_s"] for k,v in pipes.items()}
    top = sum(caps.values())
    trials = []
    for i in range(GRID,0,-1):
        row = point(top*i/GRID, law, pipes)
        errors = {k:caps[k]-q for k,q in row["flows"].items() if q > caps[k]+MASS}
        if row["p"] < floor-PRESSURE:
            errors["d"] = row["p"]-floor
        trials.append({**row, "violations":errors})
        if not errors:
            return dict(caps=caps, upper=top, trials=trials)
    raise ValueError("no predicted witness")


if __name__ == "__main__":
    for law in LAWS:
        for floor in FLOORS:
            for outage in OUTAGES:
                ref = predict(law,floor,outage)
                print(law, floor, outage, ref["upper"], len(ref["trials"]),
                      ref["trials"][0], ref["trials"][-1])
