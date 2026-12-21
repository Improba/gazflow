"""Confrontation exploratoire du prototype de rosée au tableau 2 de Folas."""
import argparse
from itertools import product
import json
from pathlib import Path
import sys

from confrontation import HERE, e08


sys.path.insert(0, str(HERE.parent / "rosee"))
from rosee import LiquidDew, content


def run(cache):
    model, _ = e08.load(cache)
    comparison = LiquidDew()
    observations = []
    # Folas et al. (2007), whole 283.15 K isotherm of table 2.
    for p, ppm in ((1_500_000, 853.0), (4_000_000, 313.9), (6_000_000, 240.2),
                   (10_000_000, 173.8), (14_000_000, 137.3), (18_000_000, 150.4)):
        t, up, ut = 283.15, 15_000, 0.5
        band = e08.bracket(model.points, p, up)
        row = {
            "pressure_pa_abs": p, "water_ppm_mol": ppm, "condenser_temperature_k": t,
            "pressure_halfwidth_pa": up, "temperature_sensitivity_halfwidth_k": ut,
        }
        observations.append(row)
        if band is None:
            row["screen"] = "outside_pressure_range"
            continue
        if not e08.below(band.high_k, t - ut):
            row["screen"] = "hydrate_not_separated"
            continue
        point = {
            "dry_mole_fractions": {"CH4": 1.0}, "aqueous_phase": "pure_water",
            "pressure_pa_abs": p, "pressure_uncertainty_pa": up,
            "temperature_k": t, "temperature_uncertainty_k": ut,
            "water_dew_point_k": t, "dew_point_uncertainty_k": ut,
            "dew_pressure_pa_abs": p, "humidity_source": "Folas et al. 2007, table 2 (condenser)",
        }
        row["product_screen"] = e08.diagnose(point, model)["reason"]
        row["pre_exclusion_hydrate_bracket_k"] = [band.low_k, band.high_k]
        scenarios = []
        for delta_p, scale_y in product((-up, 0, up), (0.95, 1, 1.05)):
            pressure = p + delta_p
            y = ppm * scale_y / 1e6
            sample = {"pressure_pa_abs": pressure, "water_mole_fraction": y}
            if not 4e6 <= pressure <= 23e6:
                sample.update(status="outside_dew_pressure", temperature_k=None)
            else:
                root = comparison.temperature(pressure, content(y))
                sample.update(status="root_unbracketed" if root is None else "calculated", temperature_k=root)
            scenarios.append(sample)
        nominal = scenarios[4]["temperature_k"]
        temperatures = [s["temperature_k"] for s in scenarios if s["status"] == "calculated"]
        row["nominal_residual_k"] = None if nominal is None else nominal - t
        row["complete_sensitivity"] = len(temperatures) == len(scenarios)
        row["evaluated_temperature_span_k"] = [min(temperatures), max(temperatures)] if temperatures else None
        row["scenarios"] = scenarios
    return {"source": "10.1016/j.fluid.2006.12.018", "equation": "CoolProp 8.1.0 HEOS", "rows": observations}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    args = parser.parse_args()
    print(json.dumps(run(args.cache), indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
