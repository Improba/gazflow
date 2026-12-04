"""Thermodynamic cross-check from CoolProp HEOS in SI."""

import json
import math

import CoolProp as package
from CoolProp import CoolProp as cp

from oracle_io import cli, load_case, output

FLUIDS = {"CH4": "Methane", "C2H6": "Ethane", "N2": "Nitrogen", "CO2": "CarbonDioxide", "H2": "Hydrogen"}


def evaluate(point, default_fractions):
    fractions = point.get("mole_fractions", default_fractions)
    if not fractions or not math.isclose(sum(fractions.values()), 1, abs_tol=1e-12, rel_tol=0):
        raise ValueError(f"invalid composition at {point['id']}")
    pairs = [(FLUIDS[name], fraction) for name, fraction in sorted(fractions.items()) if fraction > 0]
    state = cp.AbstractState("HEOS", "&".join(name for name, _ in pairs))
    if len(pairs) > 1:
        state.set_mole_fractions([fraction for _, fraction in pairs])
    pressure = point["pressure_pa_abs"]
    state.update(cp.PT_INPUTS, pressure, point["temperature_k"])
    rho = state.rhomass()
    sound = state.speed_sound()
    result = {
        "compressibility": state.compressibility_factor(),
        "density_kg_m3": rho,
        "cp_j_kg_k": state.cpmass(),
        "cv_j_kg_k": state.cvmass(),
        "joule_thomson_k_pa": state.first_partial_deriv(cp.iT, cp.iP, cp.iHmass),
        "speed_of_sound_m_s": sound,
        "isentrope_exponent": rho * sound**2 / pressure,
    }
    # The HEOS mixture transport calculation is not part of this cross-check.
    if len(pairs) == 1:
        result["dynamic_viscosity_pa_s"] = state.viscosity()
    if "outlet_pressure_pa_abs" in point:
        # Keep the inlet enthalpy in the same HEOS reference state throughout the flash.
        inlet_enthalpy = state.hmass()
        state.update(cp.HmassP_INPUTS, inlet_enthalpy, point["outlet_pressure_pa_abs"])
        result["isenthalpic_outlet_temperature_k"] = state.T()
        result["isenthalpic_temperature_change_k"] = state.T() - point["temperature_k"]
        result["flash_energy_residual_j_kg"] = state.hmass() - inlet_enthalpy
    return result


if __name__ == "__main__":
    args = cli()
    case, digest = load_case(args.case)
    if case["kind"] != "gas_properties" or case["input"]["gas"]["eos"] != "coolprop_heos":
        raise ValueError("CoolProp adapter requires a gas_properties case with the coolprop_heos EOS")
    inputs = case["input"]
    results = {"points": {p["id"]: evaluate(p, inputs["gas"].get("mole_fractions")) for p in inputs["points"]}}
    command = f"back/oracles/run.sh coolprop {case['id']} --generated-on {args.generated_on}"
    print(json.dumps(output(case, digest, "CoolProp HEOS", package.__version__, args.generated_on, command, results), indent=2, allow_nan=False))
