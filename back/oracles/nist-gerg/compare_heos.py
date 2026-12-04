"""Cross-check the NIST gas-state grid against unmodified CoolProp HEOS in SI."""
import hashlib
import json
import math
import sys
from pathlib import Path

import CoolProp
from CoolProp import CoolProp as cp

FLUID = {
    "methane": "Methane", "hydrogen": "Hydrogen", "nitrogen": "Nitrogen",
    "ethane": "Ethane", "propane": "Propane", "carbon_dioxide": "CarbonDioxide",
    "isobutane": "IsoButane", "n_butane": "n-Butane", "isopentane": "Isopentane",
    "n_pentane": "n-Pentane", "n_hexane": "n-Hexane",
}


def values(state, p):
    rho, c = state.rhomass(), state.speed_sound()
    return {
        "compressibility": state.compressibility_factor(), "density_kg_m3": rho,
        "cp_j_kg_k": state.cpmass(), "cv_j_kg_k": state.cvmass(),
        "speed_of_sound_m_s": c, "isentrope_exponent": rho * c**2 / p,
        "joule_thomson_k_pa": state.first_partial_deriv(cp.iT, cp.iP, cp.iHmass),
        "drho_dp_kg_m3_pa": state.first_partial_deriv(cp.iDmass, cp.iP, cp.iT),
        "drho_dt_kg_m3_k": state.first_partial_deriv(cp.iDmass, cp.iT, cp.iP),
    }


def compare(folder):
    case_bytes = (folder / "case.json").read_bytes()
    oracle_bytes = (folder / "oracle.json").read_bytes()
    oracle = json.loads(oracle_bytes)
    digest = hashlib.sha256(case_bytes).hexdigest()
    if digest != oracle["provenance"]["input_sha256"]:
        raise ValueError("the NIST oracle was generated for a different input")
    report = {"coolprop": CoolProp.__version__, "backend": "HEOS", "input_sha256": digest,
              "nist_output_sha256": hashlib.sha256(oracle_bytes).hexdigest(), "mixtures": {}}
    states = {}
    for pt in json.loads(case_bytes)["input"]["points"]:
        name = pt["id"].rsplit("-p", 1)[0]
        mix = tuple(pt["mole_fractions"].items())
        entry = report["mixtures"].setdefault(name, {"evaluated": 0, "unavailable": {}, "max_errors": {}})
        p = pt["pressure_pa_abs"]
        try:
            if mix not in states:
                state = cp.AbstractState("HEOS", "&".join(FLUID[k] for k, _ in mix))
                if len(mix) > 1:
                    state.set_mole_fractions([x for _, x in mix])
                states[mix] = state
            state = states[mix]
            state.update(cp.PT_INPUTS, p, pt["temperature_k"])
            if state.phase() == cp.iphase_twophase:
                raise ValueError("HEOS equilibrium flash returned a two-phase state")
            observed = values(state, p)
            if not all(math.isfinite(v) for v in observed.values()):
                raise ValueError("nonfinite property in homogeneous state")
        except (ValueError, RuntimeError) as exc:
            entry["unavailable"][pt["id"]] = str(exc)
            continue
        entry["evaluated"] += 1
        for key, value in observed.items():
            ref = oracle["results"]["points"][pt["id"]][key]
            # Absolute JT avoids dividing by a value near an inversion point.
            error = abs(value - ref) if key == "joule_thomson_k_pa" else abs((value - ref) / ref)
            if key not in entry["max_errors"] or error > entry["max_errors"][key]["error"]:
                entry["max_errors"][key] = {"error": error, "point": pt["id"], "heos": value, "nist": ref}
    # Dedicated diagnostic on the minimal failing free-flash input. It never replaces an outcome above.
    point_id = "h50-p1-t250"
    ref = oracle["results"]["points"][point_id]
    diagnostic = cp.AbstractState("HEOS", "Methane&Hydrogen")
    diagnostic.set_mole_fractions([0.5, 0.5])
    diagnostic.specify_phase(cp.iphase_gas)
    diagnostic.update(cp.PT_INPUTS, 100000.0, 250.0)
    detail = {
        "point": point_id,
        "nist_density_kg_m3": ref["density_kg_m3"],
        "heos_gas_density_kg_m3": diagnostic.rhomass(),
        "heos_dp_drho_t": diagnostic.first_partial_deriv(cp.iP, cp.iDmass, cp.iT),
        "heos_cv_j_kg_k": diagnostic.cvmass(),
    }
    diagnostic.update(cp.DmassT_INPUTS, ref["density_kg_m3"], 250.0)
    detail["heos_pressure_at_nist_mass_density_pa"] = diagnostic.p()
    report["one_point_homogeneous_gas_branch"] = detail
    return report


if __name__ == "__main__":
    print(json.dumps(compare(Path(sys.argv[1])), indent=2, allow_nan=False))
