"""Small common checks. No target access at import time."""
from hashlib import sha256
import json
import math
from pathlib import Path

HERE = Path(__file__).resolve().parent
STUDY = HERE.parents[4] / "back/crates/gazflow-study"
REFERENCE = HERE.parents[1] / "transient/b05/network-reference.py"
PROTOCOL = "74437153b6f4ba95337585fe439e2e97b8a2ffd666e46b6dfd9138305de771e1"
COUNT = 289
STEP_MS = 300_000


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def number(value):
    return type(value) in (float, int) and math.isfinite(value)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    def unique(pairs):
        obj = dict(pairs)
        require(len(obj) == len(pairs), "Duplicate JSON key")
        return obj
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def write(path, data):
    with path.open("x", encoding="utf-8") as file:
        json.dump(data, file, allow_nan=False, sort_keys=True, separators=(",", ":"))
        file.write("\n")


def spec():
    path = HERE / "protocol.json"
    require(digest(path) == PROTOCOL, "Changed protocol")
    return read(path)


def sources():
    protocol = spec()
    estimator = protocol["estimator"]
    fixed = {
        REFERENCE: protocol["reference"]["sha256"],
        STUDY / "src/state_estimation/mesh.rs": estimator["mesh_sha256"],
        STUDY / "src/state_estimation.rs": estimator["d02_sha256"],
        STUDY / "src/measurement_replay.rs": estimator["d01_sha256"],
    }
    for file, expected in fixed.items():
        require(digest(file) == expected, f"Source mismatch: {file.name}")
    paths = [*fixed, STUDY / "examples/estimate_d02_dynamic.rs",
             *(HERE / name for name in ("protocol.json", "frozen.py", "prepare.py", "score.py"))]
    return {path.name: digest(path) for path in paths}
