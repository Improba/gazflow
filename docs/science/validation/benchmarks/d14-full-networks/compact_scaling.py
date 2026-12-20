"""Contrôle du journal D14 partagé et extraction sans les identifiants de machine."""

from hashlib import sha256
import json
from pathlib import Path
import sys

from measure_d14 import reduce_samples, require


def compact(path):
    raw = path.read_bytes()
    rows = [json.loads(line) for line in raw.splitlines()]
    summary = reduce_samples(rows)
    campaign = summary["campaign"]
    require(campaign["host"]["mode"] == "shared" and not summary["decision_eligible"]
            and campaign["container"]["quotas"] == [2] and campaign["pairs"] == 20
            and set(summary["comparisons"]) == {"1v2"}, "Campagne D14 inattendue")
    first = rows[0]["record"]
    return {
        "journal_sha256": sha256(raw).hexdigest(),
        "binary_sha256": campaign["builds"]["base"],
        "samples_sha256": summary["samples_sha256"],
        "terminal_state_sha256": first["detail"]["terminal_state_hash"],
        "input_sha256": first["input_hashes"],
        "cpu_quota": 2,
        "max_step_s": int(campaign["settings"]["GAZFLOW_D14_MAX_STEP"]),
        "rows": [
            {
                "pair": r["pair"], "threads": r["threads"],
                "simulate_ms": r["record"]["duration_ms"], "elapsed_s": r["elapsed_s"],
                "cpu_s": r["cpu_s"], "rss_kib": r["peak_rss_kib"],
            }
            for r in rows
        ],
    }


if __name__ == "__main__":
    print(json.dumps(compact(Path(sys.argv[1])), indent=2, allow_nan=False))
