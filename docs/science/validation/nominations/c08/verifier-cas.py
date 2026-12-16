"""Check the frozen R10 reference with serial/parallel cuts and discounted cash flows."""
import json
import math
from pathlib import Path


def main():
    case = json.loads(Path(__file__).with_name("cas-r10.json").read_text())
    reference = case["reference"]
    temperature = case["gas_temperature_k"]
    diameter = case["diameter_m"]
    area = math.pi * diameter**2 / 4.0
    p_in = case["entry_pressure_pa_abs"]
    p_min = case["minimum_exit_pressure_pa_abs"]
    for variant, cashflows in [
        ("original", [(0, 30), (5, 40)]),
        ("upgrade", [(0, 30), (5, 22), (5, 100)]),
    ]:
        first, second = [case[variant][id] for id in ("a", "b")]
        a, b = [pipe["maximum_flow_kg_s"] for pipe in (first, second)]
        expected = [a + b, b, a]
        if expected != reference[f"{variant}_upper_kg_s"]:
            raise ValueError(f"{variant}: wrong analytical cut")
        if max(0, 7 - min(expected)) != reference[f"firm_unserved_{variant}_at_year_5_kg_s"]:
            raise ValueError(f"{variant}: wrong analytical interruption")
        discounted = sum(cost / (1.10**year) for year, cost in cashflows)
        if abs(discounted - reference[f"{variant}_present_cost_eur"]) > 1e-9:
            raise ValueError(f"{variant}: wrong present cost")
        # Conservative geometry estimate for isothermal ideal methane. The
        # actual nonlinear replay computes its own Reynolds-dependent friction.
        gas_constant = 518.3
        darcy_factor = 0.04
        for pipe in (first, second):
            squared_drop = (
                gas_constant * temperature * darcy_factor * pipe["length_m"]
                * pipe["maximum_flow_kg_s"]**2 / (diameter * area**2)
            )
            p_worst = math.sqrt(p_in**2 - squared_drop)
            if p_worst <= p_min:
                raise ValueError(f"{variant}: geometry fails pressure hypothesis")
    print("Coupes nominales et N-1, déficit ferme, géométrie et actualisation vérifiés.")


if __name__ == "__main__":
    main()
