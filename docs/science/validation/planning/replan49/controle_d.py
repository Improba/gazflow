"""Rejeu rétrospectif des prévisions, avec les réalisations de C inchangées."""
from decimal import localcontext
from hashlib import sha256
import json
from pathlib import Path
import sys

from choix import FOLLOWUP_SHA, PLANS
from controle import BASE, CUT, HERE, OTHER, STRICT_SHA, audit, ref, require, target
from controle_b import REVIEW_SHA, Review

RAW = (HERE / "protocole_d.json").read_bytes()
SPEC = json.loads(RAW)
require(sha256(RAW).hexdigest() == FOLLOWUP_SHA and SPEC["estimator_sha256"] == REVIEW_SHA
        and SPEC["truth_sha256"] == STRICT_SHA, "protocole de comparaison")


class Forecast(Review):
    schema = SPEC["schema"]

    def __init__(self):
        # Les trajectoires réutilisées sont celles du dossier de C, sans sous-cas.
        self.name = ""

    def protocol(self, name):
        return FOLLOWUP_SHA if name in (*PLANS, "estimate") else STRICT_SHA

    def command(self, name, t, estimate):
        if name == "estimate":
            return super().command(name, t, estimate)
        if name not in PLANS:
            return target(name, t, estimate)
        h = (t-CUT)/3600
        if h < 3:
            return (estimate + h*(BASE-estimate)/3, self.second + h*(OTHER-self.second)/3,
                    self.extra)
        return ref.target(name, t-CUT), OTHER, self.extra*max(0., (6-h)/3)


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        result = audit(*map(Path, sys.argv[1:]), strict=True, review=Forecast())
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if result["validated"] else 1)
