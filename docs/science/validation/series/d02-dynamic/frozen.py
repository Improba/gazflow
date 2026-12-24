"""Small common checks. No target access at import time."""
from hashlib import sha256
import json
import math
import os
from pathlib import Path

HERE = Path(__file__).resolve().parent
STUDY = HERE.parents[4] / "back/crates/gazflow-study"
REFERENCE = HERE.parents[1] / "transient/b05/network-reference.py"
CASES = {
    "single": ("protocol.json", "b6c7923138ab51f04af0c8a139cabda2131ae864e9dd817524767b45d28dd83b"),
    "coupled": ("coupled.json", "c52c21031bfb09dda4e28fffeced4977f292894ba089e6ccc84f09c40223f3aa"),
}
PROTOCOL_FILE, PROTOCOL = CASES[os.environ.get("D02_CASE", "single")]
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
    path = HERE / PROTOCOL_FILE
    require(digest(path) == PROTOCOL, "Changed protocol")
    return read(path)


# Only the version with the additional mass unit can be replayed here.
# Reconstruct the frozen D01 source as well, without rewriting the protocol.
D01_WITH_MASS = "bfd585edc93c269bbb0dba9110332bcac75e00ee1d63e5d5c941f226bfefd049"


def verify_replay(data, original):
    require(sha256(data).hexdigest() == D01_WITH_MASS, "Source mismatch: measurement_replay.rs")
    marker = b"    BarAbs,\n    Kg,\n    KgS,"
    require(data.count(marker) == 1, "Missing mass unit")
    prior = data.replace(marker, b"    BarAbs,\n    KgS,")
    require(sha256(prior).hexdigest() == original, "Changed D01 beyond the mass unit")


# Revision of 24 December 2026: zero-uncertainty injections are excluded and the
# window residual is corrected by n/(n - 2). See README.md before accepting another
# version of this file. The previous estimator is reproducible at revision 0560cddf.
MESH_WITH_RECOVERY = "4c4a35767f6e9c141f59e829283ee4c48e9eb0ab152fe1a6b9f27d6fc8ea3b2e"


def sources():
    protocol = spec()
    estimator = protocol["estimator"]
    fixed = {
        REFERENCE: protocol["reference"]["sha256"],
        STUDY / "src/state_estimation/mesh.rs": MESH_WITH_RECOVERY,
        STUDY / "src/state_estimation.rs": estimator["d02_sha256"],
        STUDY / "src/measurement_replay.rs": estimator["d01_sha256"],
    }
    for file, expected in fixed.items():
        if file == STUDY / "src/measurement_replay.rs":
            verify_replay(file.read_bytes(), expected)
        else:
            require(digest(file) == expected, f"Source mismatch: {file.name}")
    paths = [*fixed, STUDY / "examples/estimate_d02_dynamic.rs",
             *(HERE / name for name in (PROTOCOL_FILE, "frozen.py", "prepare.py", "score.py"))]
    return {path.name: digest(path) for path in paths}
