"""Trace named Rust scalar constants and solver defaults to the reviewed inventory."""

from collections import Counter
import difflib
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
CORE = HERE.parents[3] / "back/crates/gazflow-core/src"
# Literal scalar declarations, including associated and function-local constants.
CONST = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+(\w+)\s*:\s*"
    r"([ui](?:8|16|32|64|128|size)|f(?:32|64))\s*=\s*([^;]+);", re.M
)
DEFAULT = re.compile(r"^impl Default for (SolverOptions|StepControl) \{(.*?)^\}", re.M | re.S)
FIELD = re.compile(r"^\s*(\w+):\s*([0-9][0-9._eE+-]*),", re.M)


def declarations(root=CORE):
    for path in sorted(root.rglob("*.rs")):
        if path.name in {"tests.rs", "manufactured92.rs", "front90.rs"} or path.stem.endswith("_tests"):
            continue
        name = path.relative_to(root).as_posix()
        source = path.read_text(encoding="utf-8")
        # In this tree these two files end in inline test modules with constants.
        if name in {"real.rs", "transient/characteristic_pipe.rs"}:
            source = source.partition("\nmod tests {")[0]
        for symbol, kind, value in CONST.findall(source):
            yield name, symbol, kind, " ".join(value.split())
        for owner, body in DEFAULT.findall(source):
            for field, value in FIELD.findall(body):
                yield name, f"{owner}.{field}", "default", value


def inventory(text):
    for line in text.splitlines():
        if line.startswith("| `"):
            parts = line.strip("|").split("|")
            if len(parts) != 4:
                raise ValueError(f"Malformed entry {line}")
            yield tuple(p.strip().strip("`") for p in parts)


def compare(expected, observed):
    def lines(rows):
        return sorted(" | ".join(row) for row in rows)
    return list(difflib.unified_diff(lines(expected), lines(observed),
                                     "reviewed", "source", lineterm="", n=0))


def main():
    source = list(declarations())
    reviewed = list(inventory((HERE / "README.md").read_text(encoding="utf-8")))
    diff = compare(reviewed, source)
    if diff or not source:
        sys.exit("\n".join(diff) or "No scalar declarations found")
    kinds = Counter(kind for _, _, kind, _ in source)
    print(f"{len(source)} entries verified including {kinds['default']} solver defaults.")


if __name__ == "__main__":
    main()
