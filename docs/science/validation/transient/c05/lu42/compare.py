"""Measure both binaries in balanced order after one warm-up per version."""
from hashlib import sha256
import json
from os import environ
from pathlib import Path
from statistics import median
import subprocess
import sys


def run(folder, name, save):
    env = dict(environ, CASE=str(folder / "case.json"))
    if save:
        env["SAVE"] = str(folder / name)
    p = subprocess.run([folder / name, "--nocapture", "--test-threads=1"],
                       env=env, text=True, capture_output=True)
    if p.returncode:
        raise ValueError(p.stdout + p.stderr)
    results = {}
    for line in p.stdout.splitlines():
        if "RESULT " in line:
            fronts, micros, digest, mass, mol = line.split("RESULT ")[1].split()
            results[fronts] = dict(micros=int(micros), sha256=digest,
                                   mass_kg=float(mass), max_component_mol=float(mol))
    if results.keys() != {"0", "24"}:
        raise ValueError(p.stdout)
    return results


def compare(folder):
    data = (folder / "case.json").read_bytes()
    report = dict(case_sha256=sha256(data).hexdigest(),
                  selected=json.loads(data)["selected"], cases={})
    names = ("reference", "candidate")
    warm = [run(folder, name, True) for name in names]
    for count, values in warm[0].items():
        files = [(folder / f"{name}-{count}.json").read_bytes() for name in names]
        if files[0] != files[1] or sha256(files[0]).hexdigest() != values["sha256"]:
            raise ValueError("état ou bilan différent")
        report["cases"][count] = dict(sha256=values["sha256"], mass_kg=values["mass_kg"],
                                      max_component_mol=values["max_component_mol"],
                                      reference=[], candidate=[])
    for i in range(10):
        for name in (names if i%2 == 0 else names[::-1]):
            for count, values in run(folder, name, False).items():
                case = report["cases"][count]
                if case["sha256"] != values["sha256"]:
                    raise ValueError("résultat non reproductible")
                case[name].append(values["micros"])
    for case in report["cases"].values():
        before, after = (median(case[name]) for name in names)
        case.update(reference_us=before, candidate_us=after, speedup=before/after,
                    reduction_percent=100*(1-after/before))
    return report


if __name__ == "__main__":
    print(json.dumps(compare(Path(sys.argv[1])), indent=2, allow_nan=False))
