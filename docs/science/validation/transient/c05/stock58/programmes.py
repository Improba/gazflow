"""Reconstruire les quatre programmes publiés sans exécuter le solveur."""
import argparse
import json
from pathlib import Path

from reglage import HERE, actions, ref, write_once


def export(folder):
    report = json.loads((HERE / "resultats.json").read_bytes())
    ref.check(report["all_gates_pass"], "campagne non validée")
    folder.mkdir(exist_ok=True, parents=True)
    for code in ref.CODES:
        for law in ref.LAWS:
            run, = (r for r in report["runs"] if r["code"] == code and r["law"] == law)
            final = run["trials"][-1]
            ref.check(run["grid_s"] == 300 and all(final["gates"].values())
                      and final["prefix_sha256"] == run["baseline"]["prefix_sha256"],
                      "réglage non retenu")
            path = folder / f"{code}-{law}-act.json"
            write_once(path, actions(code, final["delta_pa"]))
            ref.check(ref.digest(path) == final["actions_sha256"], f"empreinte différente, {path}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    export(parser.parse_args().folder)
