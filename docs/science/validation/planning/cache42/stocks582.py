"""Compare complete 582-node runs across the inventory summation change."""
import hashlib
import json
import re
import sys
from pathlib import Path

from compare import require, same_envelope

MASS = re.compile(rb'"linepack_kg":([0-9.eE+\-]+)(?=,|})')


def measure(before, after, name, steps):
    delta = []
    digest = hashlib.sha256()
    with (before / f"{name}.jsonl").open("rb") as a, (after / f"{name}.jsonl").open("rb") as b:
        same_envelope(next(a), next(b), [b"elapsed_s"])
        for i in range(steps):
            old, new = next(a), next(b)
            same_envelope(old, new, [b"linepack_kg"])
            digest.update(new)
            difference = abs(float(MASS.search(new)[1]) - float(MASS.search(old)[1]))
            require(difference <= 1e-6, f"écart de stock à la ligne {i + 1}")
            delta.append(difference)
        same_envelope(next(a), next(b), [b"runtime_s", b"peak_kib"])
        require(not a.read(1) and not b.read(1), "données supplémentaires")
    return dict(steps=steps, changed=sum(d != 0 for d in delta),
                max_abs_kg=max(delta), samples_sha256=digest.hexdigest())


def check(before, after):
    reference = (before / "h24.json").read_bytes()
    for path in ("h24-direct.json", "h24.json"):
        require((after / path).read_bytes() == reference, "archive de minuit différente")
    result = {k: measure(before, after, k, n) for k, n in
              [("estimate", 72), ("direct", 72), ("hold", 576), ("quarter", 576)]}
    require(result["estimate"] == result["direct"], "effet du cache")
    return result


if __name__ == "__main__":
    print(json.dumps(check(Path(sys.argv[1]), Path(sys.argv[2])), indent=2))
