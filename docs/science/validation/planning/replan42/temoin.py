"""Rejouer les trois heures avec persistance de la consigne à 48 bar."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from controle import SPEC, BASE, SAVE, DAY, DT, errors, require


def witness(binary, steady, folder):
    obs = json.loads((folder / "mesures.json").read_bytes())
    for row, noise in zip(obs, SPEC["sensor_noise_pa"], strict=True):
        row["pa_abs"] = BASE + noise
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "entree.json"
        archive = Path(tmp) / "etat.json"
        path.write_text(json.dumps(obs))
        result = subprocess.run([binary, steady, "estimate", folder/"h21.json", path, archive],
                                capture_output=True, check=True, timeout=120)
        lines = result.stdout.splitlines()
        header, end = json.loads(lines[0]), json.loads(lines[-1])
        with (folder / "estimate/estimate.jsonl").open("rb") as stream:
            actual = json.loads(next(stream))
        require(header["initial_state_sha256"] == actual["initial_state_sha256"]
                and header["offset_s"] == SAVE and end["event"] == "complete"
                and end["steps"] == (DAY-SAVE)//DT and end["rejected"] == 0
                and json.loads(archive.read_bytes())["setpoint_pa"] == BASE, "témoin")
        prediction = json.loads(lines[-2])
        with (folder / "day1.jsonl").open("rb") as stream:
            for _ in range(DAY//DT+1):
                line = next(stream)
        truth = json.loads(line)
        require(prediction["time_s"] == truth["time_s"] == DAY, "heure du témoin")
        error = errors(truth, prediction)
        require(all(v > 0 for v in error.values()), "sensibilité à la mesure")
        return dict(initial_state_sha256=header["initial_state_sha256"],
                    setpoint_pa=BASE, steps=end["steps"], runtime_s=end["runtime_s"],
                    error=error)


if __name__ == "__main__":
    print(json.dumps(witness(sys.argv[1], sys.argv[2], Path(sys.argv[3])), indent=2))
