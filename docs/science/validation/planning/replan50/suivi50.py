"""Erreurs aux heures communes de J2, sans interpolation ni nouvelle décision."""
from hashlib import sha256
from itertools import chain
import json
from math import fsum, isfinite
from pathlib import Path
import sys

from controle50 import (CUT, DT, FINE, PLANS, SHA, SHA_B, SINK, Combined, errors,
                        grid, require, source)


def common_steps(folder, report, name):
    """Relire tous les pas natifs. Seuls les instants communs sont comparés."""
    expected = report["executions"][name]
    start, hours = grid(name)
    dt = FINE if name.startswith("actual_") else DT
    require(expected["dt_s"] == dt and expected["steps"] * dt == hours[-1]*3600, "pas")
    digest = sha256()
    with source(folder, name).open("rb") as stream:
        header = json.loads(next(stream))
        require(header["trial"] == name and header["offset_s"] == start, "origine")
        for i in range(1, expected["steps"]+1):
            raw = next(stream)
            digest.update(raw)
            row = json.loads(raw)
            t = start + i*dt
            require(row["event"] == "sample" and row["time_s"] == t, "instant")
            if t % DT == 0:
                yield row
        require(digest.hexdigest() == expected["samples_sha256"]
                and json.loads(next(stream))["event"] == "complete" and not stream.read(1),
                "journal modifié")


def summary(rows):
    result = {}
    for key in rows[0]:
        values = [r[key] for r in rows]
        require(all(isfinite(q) and q >= 0 for q in values), "erreurs")
        result[key] = dict(mean=fsum(values)/len(values), maximum=max(values),
                           first_max_j2_s=DT*(1+values.index(max(values))))
    return result


def compare(folder, report):
    require(report["protocol_sha256"] in (SHA, SHA_B), "protocole")
    raw = (folder / "estimate/mesures.json").read_bytes()
    require(sha256(raw).hexdigest() == report["readings_sha256"], "mesures")
    obs = json.loads(raw)
    require(Combined().fit(obs) == report["fit"], "estimation")
    result = dict(protocol_sha256=report["protocol_sha256"], choice_sha256=report["choice_sha256"],
                  validated=report["validated"], common_steps=CUT//DT, plans={})
    for row in common_steps(folder, report, "estimate"):
        midnight = row
    for name in PLANS:
        previous = chain(common_steps(folder, report, "day1"), common_steps(folder, report, "estimate"))
        forecast = common_steps(folder, report, name)
        actual = common_steps(folder, report, "actual_"+name)
        samples = {"forecast": [], "midnight": [], "previous_day_estimate": []}
        last = []
        for past, plan, real in zip(previous, forecast, actual, strict=True):
            require(past["time_s"]+CUT == plan["time_s"] == real["time_s"], "désynchronisation")
            if past["time_s"] == DT:
                nominal = -past["injections"][SINK]
            demand = -real["injections"][SINK]
            last.append(dict(demand_kg_s=abs(demand-nominal-obs[-1]["sink_122_extra_kg_s"])))
            for key, candidate in zip(samples, (plan, midnight, past), strict=True):
                row = errors(real, candidate, Combined.sensors)
                row["demand_kg_s"] = abs(demand + candidate["injections"][SINK])
                samples[key].append(row)
        require(len(last) == CUT//DT, "J2 incomplète")
        result["plans"][name] = {k: summary(v) for k, v in samples.items()}
        result["plans"][name]["last_received"] = summary(last)
    return result


if __name__ == "__main__":
    folder, path = map(Path, sys.argv[1:])
    print(json.dumps(compare(folder, json.loads(path.read_bytes())), indent=2, allow_nan=False))
