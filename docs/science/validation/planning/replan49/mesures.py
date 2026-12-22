"""Ne transmettre que les pressions reçues au plus tard à la coupure."""
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
RAW = (HERE / "protocole.json").read_bytes()
SHA = "5b9899184a3f43effb225bb490ecf061b08b3412d05611691b4d9787e9482acc"
if sha256(RAW).hexdigest() != SHA:
    raise ValueError("protocole modifié")
SPEC = json.loads(RAW)
NEWTON_SHA = "a90320afae7af6dd534d4383f0429b98d1d587cbfd9ce31b52e633621769dd7c"
STRICT_SHA = "24505f3141ceb3f66473ed76a5b17885b189575f5403c84c822300b14a03b507"


def strict_spec():
    raw = (HERE / "protocole_c.json").read_bytes()
    spec = json.loads(raw)
    if sha256(raw).hexdigest() != STRICT_SHA or spec["base_sha256"] != SHA:
        raise ValueError("protocole de reprise modifié")
    return spec

CUT, DT, SAVE = SPEC["cut_s"], SPEC["dt_s"], SPEC["save_s"]
NODE = "innode_416"


def readings(stream):
    header = json.loads(next(stream))
    if header["trial"] != "truth" or header["protocol_sha256"] not in (SHA, STRICT_SHA, NEWTON_SHA):
        raise ValueError("journal de référence attendu")
    schedule = dict(zip(SPEC["measurement_s"],
                        zip(SPEC["arrival_s"], SPEC["sensor_noise_pa"], strict=True),
                        strict=True))
    observations = []
    for t in range(SAVE + DT, CUT + 1, DT):
        row = json.loads(next(stream))
        if row["event"] != "sample" or row["time_s"] != t:
            raise ValueError(f"horloge à {t} s")
        if t in schedule:
            arrival, noise = schedule[t]
            if arrival < t:
                raise ValueError("acquisition postérieure à la réception")
            if arrival <= CUT:
                observations.append(dict(node=NODE, at_s=t, received_s=arrival,
                                         pa_abs=row["p"][NODE] + noise))
    if json.loads(next(stream))["event"] != "complete" or next(stream, None) is not None:
        raise ValueError("fin de référence")
    return observations


if __name__ == "__main__":
    with Path(sys.argv[1]).open("rb") as stream:
        print(json.dumps(readings(stream), allow_nan=False))
