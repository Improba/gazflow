"""Choix provisoire à minuit, sans accès aux trajectoires de référence."""
from hashlib import sha256
import json
from math import fsum, isfinite
from pathlib import Path
import sys

from mesures import CUT, DT, NEWTON_SHA, SHA, SPEC, STRICT_SHA

FOLLOWUP_SHA = "04609849c7ca292a489f3ad39c3c8fdbccb1265b2de8568aef84edcc6ff1a7a6"
COMBINED_SHA = "ec31c3c848d1f6739fab2045abdb401a3c3361ba83ed1a5dad7ab66d2eaf608b"
PLANS = ("hold", "quarter")
BASE_PRICE = 0.5
BAL = 1e-4


def pick(delta, floor):
    if not isfinite(delta):
        raise ValueError("écart non fini")
    if abs(delta) <= floor:
        return None
    return "quarter" if delta > 0 else "hold"


def compare(hold, quarter, premium):
    """Le service identique annule le terme livré. Le stock est crédité à 0,50 €/kg."""
    fuel = BASE_PRICE * (hold["fuel_kg"] - quarter["fuel_kg"])
    purchases = hold["premium_supply_kg"] - quarter["premium_supply_kg"]
    width = SPEC["robust_half_width_eur_kg"]
    lo, hi = max(0, premium - width), premium + width
    extreme = [fuel + p*purchases for p in (lo, hi)]
    delta = fuel + premium*purchases
    floor = 2*BAL*(BASE_PRICE + hi)
    worst = {"hold": max(0., max(extreme)), "quarter": max(0., -min(extreme))}
    preferred = [pick(v, floor) for v in extreme]
    return dict(premium_eur_kg=premium, hold_minus_quarter_eur=delta,
                price_band_eur_kg=[lo, hi], numerical_floor_eur=floor,
                nominal=pick(delta, floor), worst_regret_eur=worst,
                minimax=pick(worst["hold"] - worst["quarter"], floor),
                dominant=preferred[0] if preferred[0] == preferred[1] else None)


def inspect(path, plan):
    digest = sha256()
    fuel, supply = [], []
    with path.open("rb") as stream:
        header = json.loads(next(stream))
        if (header["trial"] != plan or header["offset_s"] != CUT
                or header["protocol_sha256"] not in (SHA, STRICT_SHA, FOLLOWUP_SHA, NEWTON_SHA, COMBINED_SHA) or not header["readings_sha256"]):
            raise ValueError("prévision attendue")
        for t in range(DT, CUT + 1, DT):
            raw = next(stream)
            digest.update(raw)
            row = json.loads(raw)
            if row["event"] != "sample" or row["time_s"] != CUT + t:
                raise ValueError("grille J2")
            fuel.append(row["station"]["fuel_kg_s"])
            if 10800 < t <= 32400:
                supply.append(fsum(q for q in row["injections"].values() if q > 0))
        end = json.loads(next(stream))
        if end["event"] != "complete" or end["rejected"] or next(stream, None) is not None:
            raise ValueError("prévision interrompue")
    return dict(archive_sha256=header["archive_sha256"], samples_sha256=digest.hexdigest(),
                fuel_kg=DT*fsum(fuel), premium_supply_kg=DT*fsum(supply))


def choose(folder):
    runs = {p: inspect(folder / (p + ".jsonl"), p) for p in PLANS}
    a, b = runs.values()
    if not a["archive_sha256"] or a["archive_sha256"] != b["archive_sha256"]:
        raise ValueError("archives incompatibles")
    stamps = []
    for plan in PLANS:
        with (folder / (plan + ".jsonl")).open("rb") as stream:
            stamps.append(json.loads(next(stream))["protocol_sha256"])
    if stamps[0] != stamps[1]:
        raise ValueError("protocoles incompatibles")
    return dict(protocol_sha256=stamps[0], forecast=runs,
                rankings=[compare(a, b, p) for p in SPEC["premium_eur_kg"]])


if __name__ == "__main__":
    print(json.dumps(choose(Path(sys.argv[1])), indent=2, allow_nan=False))
