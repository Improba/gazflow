#!/usr/bin/env python3
"""Run the NIST C++ probe on a neutral validation case."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess


COMPONENTS = (
    "methane", "nitrogen", "carbon_dioxide", "ethane", "propane", "isobutane", "n_butane",
    "isopentane", "n_pentane", "n_hexane", "n_heptane", "n_octane", "n_nonane", "n_decane",
    "hydrogen", "oxygen", "carbon_monoxide", "water", "hydrogen_sulfide", "helium", "argon",
)
PROPERTIES = (
    "compressibility", "density_kg_m3", "cp_j_kg_k", "cv_j_kg_k", "joule_thomson_k_pa",
    "speed_of_sound_m_s", "isentrope_exponent", "enthalpy_j_kg", "drho_dp_kg_m3_pa",
    "drho_dt_kg_m3_k",
)
VERSION = "3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce"
FORMULAE = {"CH4": "methane", "H2": "hydrogen", "N2": "nitrogen", "CO2": "carbon_dioxide", "C2H6": "ethane"}
COMMAND = (
    "c++ -O2 -std=c++17 -I NIST/AGA8CODE/C back/oracles/nist-gerg/probe.cpp "
    "NIST/AGA8CODE/C/GERG2008.cpp -o /tmp/nist-gerg && "
    "python3 back/oracles/nist-gerg/generate.py /tmp/nist-gerg "
    "docs/science/validation/cases/{case_id}/case.json --date {date}"
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe")
    parser.add_argument("case", type=Path)
    parser.add_argument("--date", required=True, help="ISO date of oracle generation")
    args = parser.parse_args()
    raw_case = args.case.read_bytes()
    case = json.loads(raw_case)
    gas = case["input"]["gas"]
    points = case["input"]["points"]
    lines = []
    for point in points:
        fractions = point.get("mole_fractions", gas.get("mole_fractions", {}))
        names = {FORMULAE.get(key, key): value for key, value in fractions.items()}
        if len(names) != len(fractions) or set(names) - set(COMPONENTS):
            raise ValueError(f"unknown components in {point['id']}")
        numbers = (point["pressure_pa_abs"], point["temperature_k"],
                   *(names.get(name, 0.0) for name in COMPONENTS))
        lines.append(" ".join(str(value) for value in numbers))
    proc = subprocess.run([args.probe], input="\n".join(lines) + "\n", text=True,
                          stdout=subprocess.PIPE, check=True)
    results = {}
    for point, line in zip(points, proc.stdout.splitlines(), strict=True):
        results[point["id"]] = dict(zip(PROPERTIES, map(float, line.split()), strict=True))
    output = {
        "schema": "validation-output/v1",
        "case_id": case["id"],
        "provenance": {
            "tool": "NIST AGA8 Part 2 C++ GERG-2008",
            "version": VERSION,
            "generated_on": args.date,
            "command": COMMAND.format(case_id=case["id"], date=args.date),
            "input_sha256": hashlib.sha256(raw_case).hexdigest(),
        },
        "results": {"points": results},
    }
    print(json.dumps(output, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
