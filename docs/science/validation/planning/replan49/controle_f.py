"""Croisement rétrospectif des prévisions de D et de la correction de E."""
from decimal import localcontext
from hashlib import sha256
import json
from pathlib import Path
import sys

from choix import COMBINED_SHA, FOLLOWUP_SHA, PLANS
from controle import HERE, NEWTON_SHA, audit, require
from controle_d import Forecast
from controle_e import compare_modes

RAW = (HERE / "protocole_f.json").read_bytes()
SPEC = json.loads(RAW)
require(sha256(RAW).hexdigest() == COMBINED_SHA and SPEC["forecast_sha256"] == FOLLOWUP_SHA
        and SPEC["reference_sha256"] == NEWTON_SHA, "protocole du croisement")


class Combined(Forecast):
    schema = SPEC["schema"]

    def protocol(self, name):
        return COMBINED_SHA if name in (*PLANS, "estimate") else NEWTON_SHA


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        folder, steady, data, strict, enriched = map(Path, sys.argv[1:])
        before = json.loads((enriched / "verification/rapport_d.json").read_bytes())
        witness = json.loads((folder / "reference.json").read_bytes())
        require(before["protocol_sha256"] == FOLLOWUP_SHA and witness["protocol_sha256"] == NEWTON_SHA
                and not any(k.startswith("actual") for k in witness["failures"]), "réalisations E")
        result = audit(folder, steady, data, strict=True, review=Combined())
        for name in ("day1", "truth", "actual_hold", "actual_quarter"):
            require(result["executions"][name]["samples_sha256"] ==
                    witness["executions"][name]["samples_sha256"], "réalisation différente")
        compare_modes(folder, strict, result, (enriched, before))
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if result["validated"] else 1)
