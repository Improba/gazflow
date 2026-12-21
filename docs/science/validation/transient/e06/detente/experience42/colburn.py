"""Compare directement la fermeture convective figée de R21 à la figure 4."""

import csv
from itertools import product
import json
from pathlib import Path
from statistics import mean

import CoolProp as cp
import numpy as np

HERE = Path(__file__).resolve().parent
PRESSURE, TEMPERATURE, DIAMETER = 98_000., 295.15, 0.030
SPEED_FRACTION, HEAT_FRACTION = .053, .109
SPEED_READ, HEAT_READ = 1., 3.
GRAPH_LEFT, GRAPH_RIGHT, GRAPH_TOP, GRAPH_BOTTOM = 164, 1927, 58, 568
FREQUENCY = 10.6


def film_coefficient(speed, diameter, density, viscosity, specific_heat, prandtl):
    mass_flux = density*abs(speed)
    reynolds = mass_flux*diameter/viscosity
    if reynolds <= 10_000:
        return 0., reynolds
    stanton = .023 * reynolds**(-.2) * prandtl**(-2/3)
    return stanton*specific_heat*mass_flux, reynolds


def air(pressure, temperature):
    gas = cp.AbstractState("HEOS", "Air")
    gas.update(cp.PT_INPUTS, pressure, temperature)
    return gas.rhomass(), gas.viscosity(), gas.cpmass(), gas.Prandtl()


def parse_points(path):
    with path.open(newline="") as stream:
        samples = []
        for i, row in enumerate(csv.DictReader(stream)):
            planned, x, vy, hy = (float(row[key]) for key in
                                  ("repere_ms", "x_px", "vitesse_y_px", "convection_y_px"))
            time_ms = 300*(x-GRAPH_LEFT)/(GRAPH_RIGHT-GRAPH_LEFT)
            if (planned != 10+5*i or abs(time_ms-planned) > 2.5
                    or not GRAPH_TOP < hy < vy < GRAPH_BOTTOM):
                raise ValueError(f"Lecture incohérente au repère {planned} ms")
            speed = 80*(GRAPH_BOTTOM-vy)/(GRAPH_BOTTOM-GRAPH_TOP)
            heat = 230*(GRAPH_BOTTOM-hy)/(GRAPH_BOTTOM-GRAPH_TOP)
            samples.append((time_ms, speed, heat))
    if len(samples) != 57 or any(a[0] >= b[0] for a, b in zip(samples, samples[1:])):
        raise ValueError("Nombre ou ordre des lectures différent")
    return np.array(samples)


def observation_margin(heat):
    return HEAT_FRACTION*heat + HEAT_READ


def model_row(row, properties, corners):
    time_ms, speed, heat = row
    predicted, reynolds = film_coefficient(speed, DIAMETER, *properties)
    # h est croissant en |v|, hors saut positif à Re=10 000. Les bornes
    # instrumentales et de lecture sont ajoutées, sans hypothèse gaussienne.
    peak_speed = speed*(1+SPEED_FRACTION) + SPEED_READ
    extreme = max(film_coefficient(peak_speed, d, *props)[0] for d, props in corners)
    return dict(time_ms=time_ms, speed_m_s=speed, measured_h=heat, predicted_h=predicted,
                re=reynolds, low_measured_h=heat-observation_margin(heat), upper_h=extreme)


def branch_crossing(data, low, high, increasing):
    """Les plateaux irréguliers restent en dehors des fenêtres de croisement."""
    part = data[(data[:, 0] >= low) & (data[:, 0] <= high)]
    cross = (part[:-1, 1] < 25) & (part[1:, 1] >= 25) if increasing else (
        (part[:-1, 1] > 25) & (part[1:, 1] <= 25))
    locations = np.flatnonzero(cross)
    if len(locations) != 1:
        raise ValueError("Impossible d'identifier le croisement à 25 m/s")
    a, b = part[locations[0]:locations[0]+2]
    return a + ((25-a[1])/(b[1]-a[1]))*(b-a)


def mean_transfer(path, properties):
    """Confrontation des seuls symboles de la figure 10, sans suivre ses traits."""
    series = {key: [] for key in ("1", "2", "3")}
    with path.open(newline="") as stream:
        for point in csv.DictReader(stream):
            x, y = float(point["x_px"]), float(point["y_px"])
            speed = 80*(x-251)/(2387-251)
            heat = 50+250*(1014-y)/(1014-45)
            if not (0 < speed < 80 and 50 < heat < 300):
                raise ValueError("Symbole moyen hors axe")
            series[point["serie"]].append((speed, heat))
    if any(len(series[key]) != 7 or any(a[0] >= b[0] for a, b in
                                       zip(series[key], series[key][1:])) for key in series):
        raise ValueError("Séries moyennes différentes")
    u0, h0 = np.array(series["1"]).T
    # Déformer les deux axes en faveur d'un recouvrement. Aucune
    # extrapolation hors des vitesses stationnaires effectivement lues.
    steady_u_lower = u0*(1-SPEED_FRACTION)-SPEED_READ
    steady_h_upper = h0 + observation_margin(h0)
    records = []
    for key in ("2", "3"):
        for speed, heat in series[key]:
            possible = speed*(1+SPEED_FRACTION) + SPEED_READ
            minimum = speed*(1-SPEED_FRACTION) - SPEED_READ
            if minimum < u0[0]*(1+SPEED_FRACTION)+SPEED_READ or possible > steady_u_lower[-1]:
                continue
            stationary = np.interp(speed, u0, h0)
            upper = np.interp(possible, steady_u_lower, steady_h_upper)
            predicted, steady_re = film_coefficient(speed, DIAMETER, *properties)
            # Une loi h=A*u^0.8 à propriétés constantes est concave
            # pour u >= 0. Le seuil réduit le transfert sous la courbe
            # concave. Si Re_moyen>10 000, h(u_moyen) est une borne
            # haute de la moyenne quasi stationnaire en débit unidirectionnel.
            if steady_re <= 10_000:
                raise ValueError("Rapport quasi stationnaire indéterminé au seuil")
            records.append(dict(
                series=key, speed_m_s=speed, stationary_h=stationary, pulsating_h=heat,
                measured_ratio=heat/stationary, lower_ratio=(heat-observation_margin(heat))/upper,
                steady_colburn_h=predicted, maximum_quasi_steady_ratio=1.))
    return dict(raw_symbol_counts={k: len(v) for k, v in series.items()},
                compared=len(records), lower_ratio_above_one=sum(bool(r["lower_ratio"] > 1) for r in records),
                rows=records)


def main():
    data = parse_points(HERE / "plotnikov-figure4.csv")
    properties = air(PRESSURE, TEMPERATURE)
    corners = [(d, air(p, t)) for d, p, t in product(
        (DIAMETER*(1-.006), DIAMETER*(1+.006)),
        (PRESSURE-200, PRESSURE+200), (TEMPERATURE-1, TEMPERATURE+1))]
    rows = [model_row(row, properties, corners) for row in data]
    errors = [row["predicted_h"]-row["measured_h"] for row in rows]
    deficits = [row["low_measured_h"]-row["upper_h"] for row in rows]
    loops = []
    for up_window, down_window in (((20, 45), (75, 96)),
                                   ((120, 146), (176, 195)),
                                   ((220, 244), (272, 290))):
        rise = branch_crossing(data, *up_window, True)
        fall = branch_crossing(data, *down_window, False)
        loops.append(dict(
            rise_ms=rise[0], fall_ms=fall[0], rise_h=rise[2], fall_h=fall[2],
            fall_minus_rise_h=fall[2]-rise[2],
            measured_margins_sum=observation_margin(rise[2])+observation_margin(fall[2])))
    return dict(
        source_doi="10.3390/app14177758", figure=4, frequency_hz=FREQUENCY,
        reynolds_range=[min(row["re"] for row in rows), max(row["re"] for row in rows)],
        prandtl=properties[-1], samples=rows, mean_measured_h=mean(data[:, 2]),
        pearson_r=float(np.corrcoef(data[:, 2], [r["predicted_h"] for r in rows])[0, 1]),
        mean_transfer=mean_transfer(HERE / "plotnikov-figure10.csv", properties),
        mean_predicted_h=mean(row["predicted_h"] for row in rows), mae_h=mean(map(abs, errors)),
        below_lower_observation=sum(bool(d > 0) for d in deficits),
        minimum_envelope_deficit_h=min(deficits),
        maximum_envelope_deficit_h=max(deficits), crossings_at_25_m_s=loops)


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, allow_nan=False))
