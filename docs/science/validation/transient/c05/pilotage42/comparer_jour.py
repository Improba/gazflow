"""Verify the complete replay after reusing the mixing factorization."""
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).parent


def read(path):
    return json.loads(path.read_bytes())


def normalize(doc):
    # The stationary and transient timers and peak RSS are machine measurements.
    return {**doc, "elapsed_s": None,
            "day": {**doc["day"], "elapsed_s": None, "peak_rss_kib": None}}


def encode(value):
    return json.dumps(value, sort_keys=True, allow_nan=False, separators=(",", ":")).encode()


def review(candidate, reference=None):
    raw = encode(normalize(candidate))
    digest = sha256(raw).hexdigest()
    if reference is not None and raw != encode(normalize(reference)):
        raise ValueError("Écart entre les deux simulations")
    archived = read(HERE / "journee.json")
    day = candidate["day"]
    projected = {**day, "elapsed_s": archived["elapsed_s"], "peak_rss_kib": archived["peak_rss_kib"],
                 "steps": [{k: v for k, v in row.items() if k != "closest_pa"} for row in day["steps"]]}
    if encode(projected) != encode(archived):
        raise ValueError("Écart aux observations de la journée publiée")
    if len(day["steps"]) != 325 or day["steps"][-1]["t_s"] != 86400:
        raise ValueError("Couverture incomplète")
    if reference is None and digest != read(HERE / "rejeu-lu.json")["normalized_sha256"]:
        raise ValueError("Empreinte de la simulation complète différente")
    return dict(normalized_sha256=digest, observations=len(day["steps"]),
                reference_s=archived["elapsed_s"], candidate_s=day["elapsed_s"],
                reference_peak_kib=archived["peak_rss_kib"], candidate_peak_kib=day["peak_rss_kib"])


if __name__ == "__main__":
    print(json.dumps(review(*map(lambda p: read(Path(p)), sys.argv[1:])), indent=2))
