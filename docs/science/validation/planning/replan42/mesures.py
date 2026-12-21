"""Extraire trois pressions synthétiques de J1, jamais la suite du scénario."""
import json
from hashlib import sha256
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
RAW = (HERE / "protocole.json").read_bytes()
SHA = "0d87db9023094779d79e4c446d080dc37d8885665c6a3920407582c0b076457a"
if sha256(RAW).hexdigest() != SHA:
    raise ValueError("protocole modifié")
SPEC = json.loads(RAW)


def readings(stream):
    node = SPEC["node"]
    observations = []
    if json.loads(next(stream))["trial"] != "day1":
        raise ValueError("journal J1 absent")
    for t in range(SPEC["dt_s"], SPEC["cut_s"]+1, SPEC["dt_s"]):
        row = json.loads(next(stream))
        if row["event"] != "sample" or row["time_s"] != t:
            raise ValueError(f"horloge à {t} s")
        if t in SPEC["measurement_s"]:
            noise = SPEC["sensor_noise_pa"][len(observations)]
            observations.append(dict(node=node, at_s=t, received_s=t,
                                     pa_abs=row["p"][node]+noise))
    return observations


if __name__ == "__main__":
    with Path(sys.argv[1]).open("rb") as stream:
        print(json.dumps(readings(stream), allow_nan=False))
