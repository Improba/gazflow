"""Tester les refus de l'estimateur Rust sur les véritables entrées du banc."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def check(binary, steady, folder):
    obs = json.loads((folder / "mesures.json").read_bytes())
    bad = {
        "retard": (1, "received_s", 86401, "sensor or time"),
        "futur": (2, "at_s", 86550, "sensor or time"),
        "horloge": (1, "received_s", 82799, "sensor or time"),
        "capteur": (0, "node", "other", "sensor or time"),
        "biais": (1, "pa_abs", obs[1]["pa_abs"]+300, "bad fit"),
    }
    cases = {"absent": (obs[:-1], "missing or extra observation"),
             "doublon": (obs+[obs[-1]], "missing or extra observation")}
    for label, (index, key, value, reason) in bad.items():
        rows = deepcopy(obs)
        rows[index][key] = value
        cases[label] = (rows, reason)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "entree.json"
        archive = Path(tmp) / "etat.json"
        for label, (rows, reason) in cases.items():
            path.write_text(json.dumps(rows))
            result = subprocess.run([binary, steady, "estimate", folder/"h21.json", path, archive],
                                    capture_output=True, text=True, timeout=30)
            if result.returncode == 0 or result.stdout or archive.exists() or reason not in result.stderr:
                raise ValueError(f"{label} : {result.stderr}")
            print(f"{label} refusé")


if __name__ == "__main__":
    check(sys.argv[1], sys.argv[2], Path(sys.argv[3]))
