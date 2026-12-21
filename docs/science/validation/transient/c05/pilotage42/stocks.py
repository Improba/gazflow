"""Audit the published inventory independently of the solver's step ledger."""
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import sys

from comparer_jour import HERE, encode, normalize, read

LIMIT = Fraction(1, 10_000_000)


def ledger(day, stocks):
    if len(stocks) != len(day["steps"]) + 1 or len(stocks) != 326:
        raise ValueError("Nombre de stocks incorrect")
    initial = Fraction(stocks[0])
    errors = [
        Fraction(value) - initial - Fraction(row["net_boundary_kg"])
        for value, row in zip(stocks[1:], day["steps"], strict=True)
    ]
    return dict(final_kg=float(errors[-1]), max_abs_kg=float(max(map(abs, errors))),
                above_limit=sum(abs(x) > LIMIT for x in errors),
                final_change_kg=float(Fraction(stocks[-1]) - initial))


def inventory(day):
    return [day["initial_mass_kg"], *(s["linepack_kg"] for s in day["steps"])]


def compare(candidate):
    archived = read(HERE / "journee.json")
    day = candidate["day"]
    # Restore only the old reported stocks, then check every remaining field
    # against the complete replay fingerprint (including pressure rankings).
    original = {**day, "initial_mass_kg": archived["initial_mass_kg"], "steps": [
        {**step, "linepack_kg": old["linepack_kg"]}
        for step, old in zip(day["steps"], archived["steps"], strict=True)
    ]}
    digest = sha256(encode(normalize({**candidate, "day": original}))).hexdigest()
    if digest != read(HERE / "rejeu-lu.json")["normalized_sha256"]:
        raise ValueError("Autre écart que les stocks publiés")
    stocks = inventory(day)
    return dict(normalized_sha256=sha256(encode(normalize(candidate))).hexdigest(),
                previous=ledger(archived, inventory(archived)),
                corrected=ledger(archived, stocks), stocks_kg=stocks)


if __name__ == "__main__":
    result = compare(read(Path(sys.argv[1])))
    if result != read(HERE / "stocks.json"):
        raise SystemExit("Écart au rejeu avec sommation compensée")
    print(json.dumps(result["corrected"], indent=2))
