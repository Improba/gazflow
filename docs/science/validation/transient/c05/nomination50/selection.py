"""Choix par distance aux débits nominés, avant calcul des pressions."""
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[5] / "scripts/r08-4197"))
from nominations import FOLDER, MANIFEST, withdrawals
from read import SCN, check, corpus
from islands import kind


def selection(folder):
    nodes, _, nominal = corpus(folder)
    types = {k: "entry" if kind(nodes[k]) == "source" else "exit" for k in nominal}
    ref = withdrawals((folder / SCN).read_bytes(), types)
    total = sum(abs(v) for v in ref.values())
    manifest = sha256()
    rows = []
    for path in sorted((folder / FOLDER).glob("*.scn")):
        raw = path.read_bytes()
        digest = sha256(raw).hexdigest()
        manifest.update(f"{digest}  {path.name}\n".encode("ascii"))
        current = withdrawals(raw, types)
        if path.name.startswith("nomination_hot_") and path.name != Path(SCN).name:
            delta = sum(abs(v - ref[k]) for k, v in current.items())
            if delta:
                rows.append((delta, path.name, digest, sum(current[k] != ref[k] for k in ref)))
    check(manifest.hexdigest() == MANIFEST, "Archive des nominations différente")
    rows.sort()
    return dict(manifest=MANIFEST, distinct_from_reference=len(rows), reference=Path(SCN).name,
                choices=[dict(rank=i+1, name=rows[i][1], sha256=rows[i][2],
                              different=rows[i][3], relative_l1=float(rows[i][0] / total))
                         for i in [0, len(rows)//2, len(rows)-1]])


if __name__ == "__main__":
    print(json.dumps(selection(Path(sys.argv[1])), indent=2, allow_nan=False))
