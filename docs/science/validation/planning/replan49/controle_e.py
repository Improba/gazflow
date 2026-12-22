"""Étape d'arrêt et comparaison des modes de la copie expérimentale avec C."""
from decimal import localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys

from controle import (FILES, HERE, NEWTON_SHA, NODE, STRICT_SHA, audit, combine, fit, inspect,
                      period, prior, readings, ref, require, target)

RAW = (HERE / "protocole_e.json").read_bytes()
SPEC = json.loads(RAW)
require(sha256(RAW).hexdigest() == NEWTON_SHA and SPEC["base_sha256"] == STRICT_SHA
        and sha256((HERE / "newton.patch").read_bytes()).hexdigest() == SPEC["patch_sha256"],
        "protocole E")


class Refinement:
    name = ""
    schema = SPEC["schema"]
    sensors = (NODE,)
    readings = staticmethod(readings)
    fit = staticmethod(fit)
    command = staticmethod(target)

    @staticmethod
    def protocol(name):
        return NEWTON_SHA


def gate(folder, steady, data):
    report, records, rates, inv, pipes, targets = inspect(
        folder, steady, data, strict=True, review=Refinement(), hold_only=True)
    volumes = prior.volumes(data)
    failures = report["failures"] = []
    first = ["day1", "estimate"]
    for label, keys, start in [("J1", first, "initial"), ("J2", ["hold"], "estimate"),
                               ("48h", first+["hold"], "initial"), ("reference_J1", ["day1", "truth"], "initial")]:
        rows = [r for k in keys for r in records[k]]
        if label == "48h":
            prior.hourly(rows)
        elif label != "J2":
            prior.check_continuity(rows)
        error = records[start][-1]["cumulative_error_kg"] if start != "initial" else 0
        run = report[label] = period(rows, combine(rates, keys), fsum(inv[start].values()), error,
            prior.difference(pipes[start], pipes[keys[-1]], volumes), targets, label == "48h")
        failures += [label+"/"+key for key in run["failures"]]
    try:
        ref.check_stock(report["48h"], report["48h"])
    except ValueError as exc:
        failures.append(str(exc))
    return report


def operating_state(row):
    station = row["station"]
    require(len(row["modes"]) == 23, "couverture des régulateurs")
    # value_si est un résidu numérique signé. L'identité de la contrainte
    # est portée par son équation, son sujet et son unité.
    active, = station["active_limits"]
    require(active["equation"] == "setpoint" and active["unit"] == "kilogram_per_second"
            and abs(active["value_si"]) <= 1e-6, "résidu de consigne")
    state = {key: station[key] for key in ("mode", "active_equation", "configuration_id",
                                           "bypass_direction", "setpoint")}
    state["limit"] = {k: v for k, v in active.items() if k != "value_si"}
    return {**row["modes"], "compressorStation_5": state}


def compare_modes(folder, strict, report, forecast=None):
    baseline = json.loads((strict / "verification/rapport.json").read_bytes())
    require(baseline["protocol_sha256"] == STRICT_SHA, "rapport témoin")
    for name, result in report["executions"].items():
        path = Path(FILES[name]) / (name + ".jsonl")
        changes, first, max_setpoint = 0, None, 0.
        before, after = sha256(), sha256()
        source, witness = strict, baseline
        if forecast is not None and name in ("estimate", "hold", "quarter"):
            source, witness = forecast
        with (source / path).open("rb") as a, (folder / path).open("rb") as b:
            h, k = json.loads(next(a)), json.loads(next(b))
            require(h["schedule"] == k["schedule"], "commandes modifiées")
            for _ in range(result["steps"]):
                raw, other = next(a), next(b)
                before.update(raw)
                after.update(other)
                old, new = json.loads(raw), json.loads(other)
                require(old["time_s"] == new["time_s"], "désynchronisation")
                u, v = operating_state(old), operating_state(new)
                max_setpoint = max(max_setpoint, *(abs(row["station"]["active_limits"][0]["value_si"])
                                                   for row in (old, new)))
                require(u.keys() == v.keys(), "organes modifiés")
                for key in u:
                    if u[key] != v[key]:
                        changes += 1
                        if first is None:
                            first = dict(at_s=old["time_s"], device=key, before=u[key], after=v[key])
        reference = witness["executions"][name]
        require(before.hexdigest() == reference["samples_sha256"]
                and after.hexdigest() == result["samples_sha256"], "pas modifiés")
        result.update(reference_s=reference["integration_s"], changes=changes, first_change=first,
                      max_setpoint_residual_kg_s=max_setpoint)
        if changes:
            report["failures"].append(name+"/modes")
    report["validated"] = not report["failures"]
    if not report["validated"]:
        report["scoring"] = None


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        hold = sys.argv[1] == "--hold"
        folder, steady, data, strict = map(Path, sys.argv[2:] if hold else sys.argv[1:])
        result = gate(folder, steady, data) if hold else audit(
            folder, steady, data, strict=True, review=Refinement())
        compare_modes(folder, strict, result)
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if result["validated"] else 1)
