"""Contrôle du rejeu stationnaire à modèle, consignes et amorce inchangés."""
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent


def read(path):
    return json.loads(path.read_text())


def check(test, why):
    if not test:
        raise ValueError(why)


def grid(path):
    rows = [r for r in read(path) if r["code"] == "1590"]
    check([r["delta_pa"] for r in rows] == [*range(-15000, -50001, -2500), -100000], "Grille")
    for row in rows:
        row.pop("day", None)
    return rows


def fingerprint(result):
    data = json.dumps(result, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return sha256(data.encode()).hexdigest()


def report(old, new, audit):
    archive = grid(HERE.parent / "nomination50/pression.json")
    rows = []
    for before, after in zip(archive, grid(audit), strict=True):
        offset = before["delta_pa"]
        name = f"r1590_{offset}.json"
        first, second = read(old / name), read(new / name)
        reason = first.get("refusal", {}).get("reason")
        check(reason == before.get("refusal"), "Refus historique")
        check("refusal" not in second, "Refus du rejeu")
        for doc in (first, second):
            doc.pop("elapsed_s")
        result = second.pop("result")
        digest = fingerprint(result)
        if reason is None:
            check(before == after, "Verdict modifié")
            check(digest == fingerprint(first.pop("result")), "Résultats modifiés")
        else:
            first.pop("refusal")
        check(first == second, "Paramètres ou modèle modifiés")
        rows.append(dict(delta_pa=offset, previous_refusal=reason,
                         result_sha256=digest, quality_iterations=result["quality_iterations"],
                         audit=after if reason else None))
    return dict(seed_sha256=sha256((old / "seed1590.json").read_bytes()).hexdigest(),
                rows=rows)


if __name__ == "__main__":
    print(json.dumps(report(*map(Path, sys.argv[1:])), indent=2, sort_keys=True, allow_nan=False))
