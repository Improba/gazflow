"""Correlate the single-client D09 transcript with monotonic server timings."""
import re

from preuve import require

PHASES = ("dispatch", "network", "identity", "freeze", "validation", "queue_write", "queue_read")


def annotate(log, expected_sha, rows, startup_s):
    # The driver sends synchronous requests and only accepted jobs produce a marker.
    identities = list(re.finditer(r"engine-identity-us (\d+) ([0-9a-f]{64})", log))
    ready = log.find("API disponible sur http://localhost:")
    require(len(identities) == 1 and ready >= 0, "identité moteur ou disponibilité non observée")
    identity, = identities
    require(identity[2] == expected_sha, "empreinte du moteur différente")
    timings = re.findall(r"admission-us" + r" (\d+)" * len(PHASES), log)
    require(len(rows) == len(timings), "nombre de mesures d’admission différent")
    for row, record in zip(rows, timings):
        stops = [0, *map(int, record)]
        spans = [b-a for a, b in zip(stops, stops[1:])]
        require(min(spans) >= 0 and stops[-1] <= row["client_s"] * 1e6,
                "décomposition temporelle incohérente")
        row["server_us"] = dict(zip(PHASES, spans))
        row["outside_handler_s"] = row["client_s"] - stops[-1] / 1e6
    return {"startup_s": startup_s, "engine_identity_s": int(identity[1]) / 1e6,
            "identity_before_ready": identity.start() < ready, "submissions": rows}


def check_ready(observation):
    require(observation["identity_before_ready"] and
            observation["engine_identity_s"] <= observation["startup_s"],
            "empreinte du moteur non établie avant l’annonce de disponibilité")


if __name__ == "__main__":
    import json
    from pathlib import Path
    import sys

    report = json.loads(Path(sys.argv[1]).read_text())
    for name in ("primary", "restored"):
        check_ready(report["admission_observations"][name])
    require(report["passed"], "budget D09 non respecté")
