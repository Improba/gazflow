"""Check byte parity in the frozen 69/75 suite, including the repeated smoke run."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re


def records(path):
    lines = path.read_bytes().splitlines()
    if not any(re.match(rb"test result: ok\. [45] passed; 0 failed; 0 ignored;", line)
               for line in lines):
        raise ValueError(f"{path} lacks the complete test summary")
    data = sorted(line[m.start():] for line in lines
                  if (m := re.search(rb"\b(H69|A75(?:_MAX|_STOP)?) ", line)))
    counts = Counter(line.split(b" ", 1)[0] for line in data)
    if counts != {b"H69": 37, b"A75": 81, b"A75_MAX": 7, b"A75_STOP": 1}:
        raise ValueError(f"Unexpected record counts {counts}")
    trees = [json.loads(row[4:]) for row in set(data) if row.startswith(b"H69 ")]
    grid = {(r["case"], r["dx"], r["dt"]) for r in trees if "rows" in r}
    if (len(trees) != 36 or len(grid) != 32
            or sum(len(r.get("rows", [])) for r in trees) != 6720):
        raise ValueError("Missing or repeated tree series")
    return b"\n".join(data) + b"\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    reference = records(args.before)
    if records(args.after) != reference:
        raise SystemExit("Transient records differ")
    print(hashlib.sha256(reference).hexdigest())
