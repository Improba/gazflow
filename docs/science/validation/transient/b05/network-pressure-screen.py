"""Construit le témoin GasLib-40 à pressions d'alimentation relevées en p²."""

import argparse
import json
import math
from pathlib import Path
import runpy

import numpy as np


def screen(case, stationary):
    if case["size"] != 40 or case["variant"] != "trr154_raw_boundaries":
        raise ValueError("Le témoin est défini uniquement à partir du cas GasLib-40 brut")
    flows = np.array(list(case["flow_kg_s"].values()))
    peak = int(np.argmin(flows.sum(axis=0)))
    if not np.allclose(flows[:, peak], flows.min(axis=1), rtol=0, atol=1e-10):
        raise ValueError("Les pics des demandes individuelles ne sont pas simultanés")
    pressure_sq, q = stationary(case, peak)
    names = [node["id"] for node in case["network"]["nodes"]]
    minimum = np.full(len(names), 2e6)
    c = case["contract"]["isothermal_sound_m_s"]
    for pipe, mass_flow in zip(case["network"]["edges"], q, strict=True):
        area = math.pi * pipe["diameter_m"]**2 / 4
        mach_pressure = abs(mass_flow) * c / (0.16 * area)
        for terminal in ("from", "to"):
            idx = names.index(pipe[terminal])
            minimum[idx] = max(minimum[idx], mach_pressure)
    # A uniform offset in p² preserves steady pipe flows at the screened peak.
    # Choose the smallest offset at a 1e10 Pa² resolution satisfying every pressure floor.
    required = max(0.0, float(max(minimum**2 - pressure_sq)))
    uplift = math.ceil(required / 1e10) * 1e10
    pressure = {node: math.sqrt(value**2 + uplift) for node, value in case["pressure_pa_abs"].items()}
    # Preserve the measured T0 diagnostics but use the pressure-shift invariance to seed both solvers.
    return {
        **case, "variant": "raised_supply_preserved_withdrawals",
        "pressure_pa_abs": pressure,
        "seed_pressure_pa_abs": {
            node: math.sqrt(value**2 + uplift) for node, value in case["source_pressure_pa_abs"].items()
        },
        "pressure_screen": {
            "peak_time_s": peak * case["profile_step_s"],
            "pressure_floor_pa_abs": 2e6,
            "stationary_target_max_mach": 0.16,
            "min_peak_pressure_squared_before_pa2": float(min(pressure_sq)),
            "uniform_squared_pressure_increment_pa2": uplift,
            "original_supply_pa_abs": case["pressure_pa_abs"],
            "modified_supply_pa_abs": pressure,
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    reference = runpy.run_path(str(Path(__file__).with_name("network-reference.py")))
    selected = screen(json.loads(args.case.read_bytes()), reference["steady_squared"])
    args.output.write_text(json.dumps(selected, sort_keys=True, allow_nan=False) + "\n")
    print(json.dumps(selected["pressure_screen"], indent=2))


if __name__ == "__main__":
    main()
