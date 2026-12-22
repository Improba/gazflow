"""Extraire uniquement les lectures accessibles avant minuit pour la reprise complémentaire."""
from hashlib import sha256
import json
from pathlib import Path
import sys

from mesures import CUT, DT, HERE, NODE, NEWTON_SHA, SAVE, SHA, STRICT_SHA

RAW = (HERE / "protocole_b.json").read_bytes()
REVIEW_SHA = "a379dd252933945ce5fa5e3cb13cdb5ac5fec5cebc40f200c5f86c34ac4f5cbb"
B = json.loads(RAW)
if sha256(RAW).hexdigest() != REVIEW_SHA or B["base_sha256"] != SHA:
    raise ValueError("protocole modifié")


def readings_b(stream):
    h = json.loads(next(stream))
    if h["trial"] != "truth" or h["protocol_sha256"] not in (SHA, REVIEW_SHA, STRICT_SHA, NEWTON_SHA):
        raise ValueError("référence attendue")
    nominal = h["schedule"]["knots"][0]["conditions"]["mass_injection_kg_s"]["sink_122"]
    observations = []
    for t in range(SAVE + DT, CUT + 1, DT):
        row = json.loads(next(stream))
        if row["event"] != "sample" or row["time_s"] != t:
            raise ValueError("date manquante")
        if t in B["times_s"]:
            i = B["times_s"].index(t)
            arrival = B["arrival_s"][i]
            if t <= arrival <= CUT:
                observations.append(dict(at_s=t, received_s=arrival,
                    innode_416_pa=row["p"][NODE] + B["noise_pa_21"][i],
                    innode_382_pa=row["p"]["innode_382"] + B["noise_pa_18"][i],
                    sink_122_extra_kg_s=nominal - row["injections"]["sink_122"] + B["noise_kg_s"][i]))
    if json.loads(next(stream))["event"] != "complete" or next(stream, None) is not None:
        raise ValueError("fin de référence")
    return observations


if __name__ == "__main__":
    with Path(sys.argv[1]).open("rb") as stream:
        print(json.dumps(readings_b(stream), allow_nan=False))
