"""Comparer les 288 pas du doublement à plafond de 300 s, sans interpolation."""
import argparse
from hashlib import sha256
import json
from math import nextafter
from pathlib import Path

from audit import M, P, Q, d14, positive, number, require


def read(folder):
    report = d14(folder, 300)
    require(report["passed"], "Contrôle temporel non satisfait")
    raw = (folder / "default.samples.json").read_bytes()
    meta = json.loads((folder / "default.meta.json").read_bytes())
    require(sha256(raw).hexdigest() == meta["samples_sha256"], "Échantillons modifiés")
    record = (folder / "default.json").read_bytes()
    require(sha256(record).hexdigest() == meta["record_sha256"], "Rapport modifié")
    case = json.loads(record)
    result = {"binary": report["binary"], "samples": meta["samples_sha256"]}
    for key in ("network_hash", "conditions_hash", "reference_density_kg_m3"):
        result[key] = case.pop(key)
    for key in ("detail", "duration_ms", "outcome"):
        case.pop(key)
    return case, result, json.loads(raw)


def differences(left, right):
    maxima = {}
    count = 0
    for a, b in zip(left, right, strict=True):
        count += 1
        require(a["time_s"] == b["time_s"] == 300 * count, "Calendrier différent")
        for field, size, valid in ((P, 135, positive), (Q, 170, number), (M, 1, positive)):
            x, y = ({None: row[field]} if field == M else row[field] for row in (a, b))
            require(len(x) == size and x.keys() == y.keys()
                    and all(map(valid, x.values())) and all(map(valid, y.values())),
                    "Champs incomplets ou incorrects")
            delta, point = max((abs(val - y[k]), k) for k, val in x.items())
            if field not in maxima or delta > maxima[field]["absolute"]:
                maxima[field] = dict(absolute=delta, time_s=a["time_s"], point=point)
    require(count == 288, "Journée incomplète")
    return maxima


def compare_builds(base, candidate):
    old, before, left = read(base)
    new, after, right = read(candidate)
    require(old == new and before["binary"] != after["binary"], "Entrées ou binaires incompatibles")
    # The gas conversion itself changed. Keep both SI identities in the report.
    rho = before["reference_density_kg_m3"]
    require(positive(rho) and after["reference_density_kg_m3"] == nextafter(rho, 0)
            and all(before[k] != after[k] for k in ("network_hash", "conditions_hash")),
            "Cette comparaison est limitée aux deux conversions documentées")
    return dict(base=before, candidate=after, maxima=differences(left, right),
                steps=288, input_hashes=old["input_hashes"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare_builds(args.base, args.candidate), indent=2, allow_nan=False))
