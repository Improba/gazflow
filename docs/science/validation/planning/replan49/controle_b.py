"""Relecture des deux reprises après le refus de l'estimation de stock à une seule pression."""
from decimal import localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys

from controle import (BASE, CUT, DT, H21, OTHER, SAVE, SHA, combine, inspect, period, prior,
                      require, target)
from mesures_b import B, REVIEW_SHA, readings_b


class Review:
    readings = staticmethod(readings_b)
    sensors = tuple(B["sensors"][:2])
    schema = B["schema"]

    def __init__(self, name):
        require(name in ("review", "review2"), "cas de reprise")
        self.name = name
        self.truth = B[name]

    def protocol(self, name):
        if name == "day1" or (name == "truth" and self.name == "review"):
            return SHA
        return REVIEW_SHA

    def fit(self, obs):
        require([r["at_s"] for r in obs] == B["times_s"][:2] and
                all(r["at_s"] <= r["received_s"] <= CUT for r in obs), "horloge")
        x = [(r["at_s"] - H21)/10800 for r in obs]
        residuals = []
        values = []
        for field, base in (("innode_416_pa", BASE), ("innode_382_pa", OTHER)):
            slope = fsum(t*(r[field]-base) for t, r in zip(x, obs))/fsum(t*t for t in x)
            residuals.extend(abs(base + t*slope - r[field]) for t, r in zip(x, obs))
            require(abs(slope) <= 25000 and max(residuals) <= 100, "rampe")
            values.append(base+slope)
        self.extra = fsum(r["sink_122_extra_kg_s"] for r in obs)/2
        require(abs(self.extra) <= 1, "débit")
        self.second = values[1]
        return dict(endpoint_pa=values[0], second_pa=self.second, extra_kg_s=self.extra,
                    max_residual_pa=max(residuals))

    def command(self, name, t, estimate):
        if name == "day1":
            return target(name, t, estimate)
        require(name in ("truth", "estimate") and SAVE <= t <= CUT, "horloge J1")
        if name == "truth":
            p, q = self.truth["truth_21_pa"], self.truth["truth_18_pa"]
            _, a, b = self.truth["extra_kg_s"]
        else:
            p, q = estimate, self.second
            a = b = self.extra
        f = max(0., (t-H21)/10800)
        d = a*(t-SAVE)/10800 if t <= H21 else a + f*(b-a)
        return BASE + f*(p-BASE), OTHER + f*(q-OTHER), d


def replay(folder, steady, data, name, reference):
    review = Review(name)
    with (folder / "estimate/estimate.jsonl").open("rb") as stream:
        next(stream)
        digest = sha256()
        for t in range(SAVE+DT, CUT+1, DT):
            raw = next(stream)
            digest.update(raw)
            if t == H21:
                review.nominal = json.loads(raw)
                require(review.nominal["time_s"] == t, "horloge témoin")
        nominal_sha = digest.hexdigest()
        require(nominal_sha == reference["estimate"]["samples_sha256"], "témoin modifié")
    report, records, rates, inv, pipes, targets = inspect(folder, steady, data, review=review)
    report["nominal_samples_sha256"] = nominal_sha
    if name == "review":
        require(report["executions"]["truth"]["samples_sha256"] ==
                reference["truth"]["samples_sha256"], "référence modifiée")
    volumes = prior.volumes(data)
    for branch in ("truth", "estimate"):
        rows = records["day1"] + records[branch]
        prior.check_continuity(rows)
        report[branch] = period(rows, combine(rates, ["day1", branch]), fsum(inv["initial"].values()),
                                0, prior.difference(pipes["initial"], pipes[branch], volumes),
                                targets, False)
    improvement = report["better_than_predicted_21h_beyond_tolerance"]
    report["better_than_nominal_archive"] = all(report["midnight_errors"]["estimate"][key]
                                                < report["midnight_errors"]["nominal_21"][key]
                                                for key in ("linepack_kg", "max_hidden_pressure_pa"))
    report["better_than_own_checkpoint"] = improvement["linepack_kg"] and improvement["max_hidden_pressure_pa"]
    return report


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        folder, steady, data = map(Path, sys.argv[1:])
        first, *_ = inspect(folder, steady, data, first_only=True)
        result = {name: replay(folder, steady, data, name, first["executions"])
                  for name in ("review", "review2")}
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(int(any(r[s]["failures"] for r in result.values() for s in ("truth", "estimate"))))
