"""Contrôle binaire des trajectoires contre le rejeu sans cache de replan42."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
from statistics import median


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def same_envelope(first, second, fields):
    """Retirer uniquement les champs numériques de mesure (objets plats à ce niveau)."""
    def filtered(line):
        for field in fields:
            line, count = re.subn(rb'"' + field + rb'":[0-9.eE+\-]+(?=,|})', b'', line)
            require(count == 1, f"nombre de champs {field} inattendu")
        return line

    require(filtered(first) == filtered(second), "enveloppes différentes")


def compare(reference, candidate, case, control):
    direct = case == "direct"
    trial = "estimate" if direct else case
    folder = "estimate" if trial == "estimate" else "plans"
    count = control["steps"]
    digest = sha256()
    with (reference / folder / f"{trial}.jsonl").open("rb") as old, \
            (candidate / f"{case}.jsonl").open("rb") as new:
        same_envelope(next(old), next(new), [b"elapsed_s"])
        for i in range(1, count + 1):
            row = next(old)
            require(row == next(new), f"{case} différent au pas {i}")
            digest.update(row)
        require(digest.hexdigest() == control["samples_sha256"], f"{case} non certifié")
        before, after = next(old), next(new)
        same_envelope(before, after, [b"runtime_s", b"peak_kib"])
        require(not old.read(1) and not new.read(1), "données supplémentaires")
    end = json.loads(after)
    require(end["event"] == "complete" and end["steps"] == end["stages"] == count
            and end["rejected"] == 0 and not end["reductions"], "fin incorrecte")
    if trial == "estimate":
        archive = (candidate / ("h24-direct.json" if direct else "h24.json")).read_bytes()
        require(archive == (reference / "estimate/h24.json").read_bytes()
                and sha256(archive).hexdigest() == end["saved_archive_sha256"], "archive différente")
    stats = json.loads((candidate / f"{case}.log").read_text())
    calls, hits = stats["calls"], stats["hits"]
    require(0 <= hits <= calls and 0 <= stats["entries"] <= stats["capacity"] == 4096,
            "compteurs invalides")
    require(end["runtime_s"] > 0 and end["peak_kib"] > 0, "temps ou mémoire invalide")
    require((calls == 0) == direct, "mauvaise option de cache")
    base = json.loads(before)
    return dict(case=case, steps=count, samples_sha256=digest.hexdigest(),
                reference_s=base["runtime_s"], runtime_s=end["runtime_s"],
                reference_peak_kib=base["peak_kib"], peak_kib=end["peak_kib"],
                cache=stats, hit_fraction=hits / calls if calls else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path, nargs=3)
    args = parser.parse_args()
    require(len({p.resolve() for p in args.candidate}) == 3, "trois dossiers distincts requis")
    prior = Path(__file__).resolve().parent.parent / "replan42/rapport.json"
    runs = json.loads(prior.read_text())["executions"]
    results = {"direct": compare(args.reference, args.candidate[0], "direct", runs["estimate"])}
    for trial in ("estimate", "hold", "quarter"):
        samples = [compare(args.reference, path, trial, runs[trial]) for path in args.candidate]
        seconds = [s.pop("runtime_s") for s in samples]
        peaks = [s.pop("peak_kib") for s in samples]
        require(samples[0] == samples[1] == samples[2],
                f"{trial} compteurs ou empreintes différents entre les répétitions")
        results[trial] = dict(samples[0], runtime_s=seconds, peak_kib=peaks,
                              median_s=median(seconds), maximum_s=max(seconds))
    totals = [sum(results[t]["runtime_s"][i] for t in ("estimate", "hold", "quarter"))
              for i in range(3)]
    results["total"] = dict(runtime_s=totals, median_s=median(totals), maximum_s=max(totals))
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
