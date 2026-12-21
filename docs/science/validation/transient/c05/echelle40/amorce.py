"""Extraire une amorce complète d'un journal N12 ou d'un rejeu echelle40."""
from hashlib import sha256
import json
from pathlib import Path
import struct
import sys

FIELDS = {"p": 4197, "flow": 4466, "internal": 3537}
N12_HASH = "e44de4887ff96a2ce31e98941e1aebb695eb9743f8f61b78500ba4367483e050"


def vector_hash(seed):
    digest = sha256()
    for field in ("p", "flow", "internal"):
        for _, value in sorted(seed[field].items()):
            values = value if field == "internal" else [value]
            for scalar in values:
                digest.update(struct.pack("<d", scalar))
    return digest.hexdigest()


def extract(raw):
    if raw.lstrip().startswith("{"):
        result = json.loads(raw)["result"]
        seed = {field: result[field] for field in FIELDS}
    else:
        seed = {field: {} for field in FIELDS}
        count = 0
        for line in raw.splitlines():
            if line.startswith("R08-BEGIN "):
                begin = json.loads(line.removeprefix("R08-BEGIN "))
                if begin["controls"] != "eac8d0cf55f792ea37a440c56bff787923036ad0097f8cd0e6b394bf98250f5e":
                    raise ValueError("empreinte des commandes N12")
                count += 1
            if line.startswith("R08-DATA "):
                row = json.loads(line.removeprefix("R08-DATA "))
                if row["field"] in FIELDS:
                    target = seed[row["field"]]
                    for key, value in row["data"]:
                        if key in target:
                            raise ValueError(f"champ répété {key}")
                        target[key] = value
        if count != 1 or vector_hash(seed) != N12_HASH:
            raise ValueError("trace de l’état N12")
    if any(len(seed[field]) != count for field, count in FIELDS.items()):
        raise ValueError("couverture de l’amorce")
    if sum(map(len, seed["internal"].values())) != 755:
        raise ValueError("maillage de l’amorce")
    return seed


if __name__ == "__main__":
    seed = extract(Path(sys.argv[1]).read_text())
    print(vector_hash(seed), file=sys.stderr)
    print(json.dumps(seed, separators=(",", ":"), allow_nan=False, sort_keys=True))
