#!/bin/sh
# Run only inside the budgeted backend container, from the patched copy of back.
set -eu
dest=$(cd .. && pwd)
test -f crates/gazflow-io/benches/d14_full_networks.rs
grep -q GAZFLOW_D14_CALLER crates/gazflow-io/benches/d14_full_networks.rs
export RUSTFLAGS="-C target-cpu=native"
export CARGO_BUILD_JOBS=1
# Ensure the shared target cache cannot supply an older workspace's core.
if test -w crates/gazflow-core/src/lib.rs; then
    touch crates/gazflow-core/src/lib.rs crates/gazflow-io/benches/d14_full_networks.rs
fi
cargo build --locked --release -j 1 -p gazflow-io --bench d14_full_networks \
    --features nlp-ipopt --message-format=json-render-diagnostics > "$dest/build.jsonl"
python3 -B - "$dest" <<'PY'
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys

folder = Path(sys.argv[1])
artifacts = [o for o in map(json.loads, (folder / "build.jsonl").read_text().splitlines())
             if o["reason"] == "compiler-artifact"]
def target(name, crate):
    item, = [o for o in artifacts if o["target"]["name"] == name]
    if (item["fresh"] or "nlp-ipopt" not in item["features"] or "d14-timings" in item["features"]
            or Path(item["manifest_path"]) != Path.cwd() / "crates" / crate / "Cargo.toml"):
        raise ValueError(f"{name} non reconstruit ou mauvaise configuration")
    print(name, item["manifest_path"], item["features"])
    return item

target("gazflow_core", "gazflow-core")
executable = target("d14_full_networks", "gazflow-io")["executable"]
result = folder / "d14-pool"
shutil.copy2(executable, result)
print(sha256(result.read_bytes()).hexdigest(), result)
PY
