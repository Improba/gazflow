"""Comparer le premier passage chronométré du banc et du moteur local avec table."""
from pathlib import Path
import sys
from mesurer_cli import CASES, HOURS, read, require


def compare(cli, runs, case):
    output = read(cli / "pressure_table" / f"{case}-1.json")["result"]
    full = read(runs / case / "a1800-run1/samples.json")
    require(output["status"] == "converged" and output["model_stamp"]["eos_evaluation"] == "pressure_table"
            and output["accepted_step_count"] == len(full), case)
    common = [row for row in full if row["time_s"] in HOURS]
    require([row["time_s"] for row in common] == HOURS, case)
    for web, bench in zip(output["accepted_steps"], common, strict=True):
        require(len(bench["pressure_pa_abs"]) == 135 and len(bench["mass_flow_kg_s"]) == 170
                and web["time_s"] == bench["time_s"]
                and web["pressure_pa_abs"] == bench["pressure_pa_abs"]
                and web["inlet_mass_flow_kg_s"] == bench["mass_flow_kg_s"]
                and web["linepack_kg"] == bench["linepack_kg"], f"{case} à {bench['time_s']} s")
    print(case, len(full), "pas,", len(common), "sorties horaires identiques pour les grandeurs comparées")


if __name__ == "__main__":
    for key in CASES:
        compare(Path(sys.argv[1]), Path(sys.argv[2]), key)
