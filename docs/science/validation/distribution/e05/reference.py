"""Valeurs analytiques E05. Entrées en Pa absolus, m, mm et g/s."""
from decimal import Decimal as D, localcontext
import json

PI = D("3.141592653589793238462643383279502884197")
RT = 500 * 300


def recovered_pa(start_kpa, end_kpa):
    return float((D(end_kpa) - D(start_kpa)) * 1000)


def square_drop(length_m, diameter_mm, flow_g_s, darcy="0.02"):
    if diameter_mm <= 0 or length_m <= 0 or flow_g_s < 0:
        raise ValueError("Géométrie ou débit hors du domaine de la référence.")
    diameter = D(diameter_mm) / 1000
    area = PI * diameter ** 2 / 4
    factor = D(darcy) if darcy is not None else (-2 * (D("0.0001") / (D("3.7") * diameter)).log10()) ** -2
    return factor * length_m * RT / diameter * (D(flow_g_s) / 1000 / area) ** 2


def downstream(pressure, length_m, diameter_mm, flow_g_s, darcy="0.02"):
    p2 = D(pressure)**2 - square_drop(length_m, diameter_mm, flow_g_s, darcy)
    if pressure <= 0 or p2 <= 0:
        raise ValueError("Aucune pression absolue strictement positive.")
    return p2.sqrt()


def reference():
    with localcontext() as ctx:
        ctx.prec = 36
        junction2 = D(103325)**2 + square_drop(100, 75, 8)
        source2 = junction2 + square_drop(100, 90, 16)
        # Deux chemins de 200 m. La conductance varie comme D^(5/2).
        share = D(16) / (1 + (D(90) / 75) ** D("2.5"))
        mesh_out = downstream(103925, 200, 75, share)
        assert abs(mesh_out - downstream(103925, 200, 90, 16 - share)) < D("1e-25")
        gravity_height = D("9.80665") * 38
        gas = [103925 * (-gravity_height * i / (11 * RT)).exp() for i in range(12)]
        air = 101325 * (-gravity_height / (287 * 300)).exp()
        cascade = []
        for flow in (8, 16):
            p = downstream(104000, 300, 75, flow)
            cascade.append(dict(inlet2_pa_abs=float(p), out_pa_abs=float(min(p, 103400))))
        sizes = (63, 75, 90)
        diameters = []
        for flow in (8, 12, 16):
            pressures = [float(downstream(103925, 300, d, flow, None)) for d in sizes]
            smallest = next((d for d, p in zip(sizes, pressures) if p >= 103325), None)
            diameters.append(dict(out_pa_abs=pressures, smallest_mm=smallest))
        return {
            "tree": dict(junction_pa_abs=float(junction2.sqrt()), source_pa_abs=float(source2.sqrt())),
            "mesh": dict(flow_kg_s=[float(share / 1000), float((16 - share) / 1000)],
                         mid_pa_abs=float(downstream(103925, 100, 75, share)), out_pa_abs=float(mesh_out)),
            "column": dict(gas_pa_abs=list(map(float, gas)), air_pa_abs=float(air),
                           top_pa_gauge=float(gas[-1] - air)),
            "cascade": cascade,
            "diameters": diameters,
        }


if __name__ == "__main__":
    print(json.dumps(reference(), ensure_ascii=False, indent=2, allow_nan=False))
