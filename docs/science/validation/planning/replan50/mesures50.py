"""Observations disponibles à minuit, après vérification des 144 pas de référence."""
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "replan49"))
from mesures_b import B, CUT, DT, SAVE, STRICT_SHA

RAW = (HERE / "protocole.json").read_bytes()
SHA = "540fc3fbdc674756d4ce3cf72471f963bb572617c60f9cd3bdf4451284a17211"
SPEC = json.loads(RAW)
FINE = SPEC["reference_step_s"]
if (sha256(RAW).hexdigest() != SHA or SPEC["controls_sha256"] != STRICT_SHA
        or SPEC["start_s"] != SAVE or SPEC["forecast_step_s"] != DT or DT != 2 * FINE):
    raise ValueError("protocole de grille")


def readings(stream):
    h = json.loads(next(stream))
    if (h["event"] != "initial" or h["trial"] != "truth" or h["protocol_sha256"] != SHA
            or h["offset_s"] != SAVE or h["stamp"]["solver_options"]["step_control"]["max_seconds"] != FINE):
        raise ValueError("référence attendue")
    nominal = h["schedule"]["knots"][0]["conditions"]["mass_injection_kg_s"]["sink_122"]
    observations = []
    for t in range(SAVE + FINE, CUT + 1, FINE):
        row = json.loads(next(stream))
        if row["event"] != "sample" or row["time_s"] != t:
            raise ValueError("grille de référence")
        if t in B["times_s"]:
            i = B["times_s"].index(t)
            arrival = B["arrival_s"][i]
            if t <= arrival <= CUT:
                observations.append(dict(at_s=t, received_s=arrival,
                    innode_416_pa=row["p"]["innode_416"] + B["noise_pa_21"][i],
                    innode_382_pa=row["p"]["innode_382"] + B["noise_pa_18"][i],
                    sink_122_extra_kg_s=nominal - row["injections"]["sink_122"] + B["noise_kg_s"][i]))
    end = json.loads(next(stream))
    if (end["event"] != "complete" or end["steps"] != (CUT-SAVE)//FINE
            or end["rejected"] or next(stream, None) is not None):
        raise ValueError("fin de référence")
    return observations


if __name__ == "__main__":
    with Path(sys.argv[1]).open("rb") as stream:
        print(json.dumps(readings(stream), allow_nan=False))
