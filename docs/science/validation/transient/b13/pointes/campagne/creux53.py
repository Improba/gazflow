"""Rejeu ciblé à partir du résultat local complet, sans consulter la référence avant calcul."""
import json
from pathlib import Path
import subprocess
import sys
import time
from mesurer_cli import read, require, HOURS

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from cibler import cli_target


def repeat(root, engine):
    predicted = cli_target(read(root / "r10-53-out.json"))
    data = read(root / "r10-53.json")
    data["request"]["output_times_s"] = sorted([*HOURS, predicted])
    source = root / "target53.json"
    with source.open("x") as stream:
        json.dump(data, stream)
    with (root / "target53-out.json").open("xb") as stream:
        start = time.perf_counter()
        subprocess.run([engine, "run", source], stdout=stream, timeout=360, check=True)
        elapsed = time.perf_counter() - start
    (root / "target53-time.json").write_text(json.dumps(elapsed))


def review(root):
    predicted = cli_target(read(root / "r10-53-out.json"))
    result = read(root / "target53-out.json")["result"]
    fine = read(root / "test-75.json")["result"]
    rows = {r["time_s"]: r for r in result["accepted_steps"]}
    require(predicted in rows and result["status"] == "converged" and HOURS[-1] in rows, "Rejeu incomplet")
    s = result["summary"]
    stock = s["accepted"]["linepack_kg"]["min"]
    ref = fine["summary"]["accepted"]["linepack_kg"]["min"]
    return dict(predicted_s=predicted, observed=stock, reference=ref, delta_kg=stock["value"] - ref["value"],
                hourly_kg=max(abs(r["linepack_kg"]-rows[r["time_s"]]["linepack_kg"])
                              for r in fine["accepted_steps"] if r["time_s"] in HOURS),
                seconds=read(root / "target53-time.json"), balance_kg=s["residual"]["signed_kg"],
                limits=s["node_pressure_limits"], steps=s["accepted_steps"])


if __name__ == "__main__":
    root = Path(sys.argv[1])
    if len(sys.argv) > 2:
        repeat(root, Path(sys.argv[2]).resolve())
    print(json.dumps(review(root), indent=2, allow_nan=False))
