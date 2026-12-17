"""E08: offline screening of methane with pure water. No flow or kinetics."""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
from math import inf, nextafter
from pathlib import Path
import sys
from urllib.request import urlopen


HERE = Path(__file__).resolve().parent
CACHE = HERE / ".cache"
DOCS = HERE.parents[1] / "docs/science/validation/hydrates-e08"
ROOT = "https://gashydrates.nist.gov/hydrate-browser/"
DIGESTS = {
    "dataset_jsons.json": "01a0bc1d2c984c9c1d9eea39b6f57b9b6fe1730c977da3d308bae6ab16407141",
    "references_jsons.json": "660314d848805ba1a544637c5f354b80603ebd147dd3615b29c35cd615d1d734",
}
# Dataset number -> (reference number, expected rows, first author).
SOURCES = {569: (167, 30, "Nixdorf"), 446: (145, 10, "Yang"), 1006: (279, 13, "Deaton")}
NUMERIC = {"pressure_pa_abs", "pressure_uncertainty_pa", "temperature_k",
           "temperature_uncertainty_k", "water_dew_point_k", "dew_point_uncertainty_k",
           "dew_pressure_pa_abs"}
FIELDS = NUMERIC | {"humidity_source", "aqueous_phase", "dry_mole_fractions"}


@dataclass(frozen=True)
class Point:
    index: int
    p: float  # absolute Pa
    up: float
    t: float  # K
    ut: float


@dataclass(frozen=True)
class Bracket:
    left: Point
    right: Point
    interpolated_k: float
    low_k: float
    high_k: float


@dataclass(frozen=True)
class Model:
    points: tuple[Point, ...]
    conflicts: tuple[tuple[float, float], ...]


def number(value):
    return type(value) in (float, int) and -sys.float_info.max <= value <= sys.float_info.max


def below(a, b):
    # A one-ULP outward expansion on each side avoids treating binary
    # representation of equal decimal endpoints as a resolved separation.
    return nextafter(a, inf) < nextafter(b, -inf)


def unique_fields(pairs):
    values = dict(pairs)
    if len(values) != len(pairs):
        raise ValueError("duplicate input field")
    return values


def verified(cache, filename, fetch):
    path = cache / filename
    if not path.exists() and fetch:
        cache.mkdir(parents=True, exist_ok=True)
        with urlopen(ROOT + filename, timeout=60) as response:
            data = response.read(12_000_000)
        if sha256(data).hexdigest() != DIGESTS[filename]:
            raise ValueError(f"{filename}: unexpected download, review the new release")
        with path.open("xb") as target:
            target.write(data)
    data = path.read_bytes()
    if sha256(data).hexdigest() != DIGESTS[filename]:
        raise ValueError(f"{filename}: SHA-256 mismatch")
    return json.loads(data)


def extract(dataset, refid, count):
    if (dataset["refid"] != refid or sorted(dataset["GHPhaseList"]) != ["A", "G", "GH"]
            or sorted((c["cid"], c["preferred_name"]) for c in dataset["GHSample"])
            != [(4, "water"), (15, "methane")] or len(dataset["GHTP"]) != count):
        raise ValueError("unexpected components, phases or dataset")
    points = []
    for index, row in enumerate(dataset["GHTP"], 1):
        p, up, t, ut = (row[k] for k in ("pressure", "press_uncert", "temperature", "temp_uncert"))
        if (row["GHProp"] is not None or row["GHComposition"] != []
                or not all(number(v) and v > 0 for v in (p, up, t, ut)) or up >= p or ut >= t):
            raise ValueError("expected equilibrium temperatures and pressures with uncertainties")
        points.append(Point(index, p * 1000, up * 1000, t, ut))
    return tuple(points)


def bracket(points, p, up):
    """Report a linear estimate but use a wider monotone enclosure for screening."""
    left = next((r for r in reversed(points) if r.p + r.up <= p - up), None)
    right = next((r for r in points if r.p - r.up >= p + up), None)
    if left is None or right is None:
        return None
    a, b = next((a, b) for a, b in zip(points, points[1:]) if a.p <= p <= b.p)
    estimate = a.t + (p - a.p) * (b.t - a.t) / (b.p - a.p)
    return Bracket(left, right, estimate, left.t - left.ut, right.t + right.ut)


def compare(points, witnesses):
    """Score all eligible points first. No point is removed for disagreement."""
    errors, outside, incompatible, conflicts = [], [], [], []
    for sample in witnesses:
        band = bracket(points, sample.p, sample.up)
        if band is None:
            outside.append(sample.index)
            continue
        errors.append(band.interpolated_k - sample.t)
        if below(sample.t + sample.ut, band.low_k) or below(band.high_k, sample.t - sample.ut):
            incompatible.append(sample.index)
            conflicts.append((band.left.p - band.left.up, band.right.p + band.right.up))
    if not errors:
        raise ValueError("no independent measurements in range")
    return {
        "compared": len(errors), "outside_rows": outside, "incompatible_rows": incompatible,
        "bias_k": sum(errors) / len(errors),
        "mae_k": sum(map(abs, errors)) / len(errors), "max_abs_k": max(map(abs, errors)),
    }, tuple(conflicts)


def load(cache, fetch=False):
    datasets = verified(cache, "dataset_jsons.json", fetch)
    references = verified(cache, "references_jsons.json", fetch)
    series = {}
    for key, (refid, count, name) in SOURCES.items():
        dataset, = (d for d in datasets if d["dsetid"] == key)
        reference, = (r for r in references if r["refid"] == refid)
        if not reference["author_list"][0]["fullnm"].startswith(name + ","):
            raise ValueError("unexpected author")
        series[key] = extract(dataset, refid, count)
    # Stop BEFORE the first pair whose pressure or temperature intervals overlap.
    raw = series[569]
    stop = next((i for i, (a, b) in enumerate(zip(raw, raw[1:]))
                 if a.p + a.up >= b.p - b.up or a.t + a.ut >= b.t - b.ut), len(raw))
    points = raw[:stop]
    if len(points) != 15:
        raise ValueError("unexpected extent of the resolved monotone branch")
    comparisons, conflicts = {}, ()
    for key in (446, 1006):
        result, incompatible = compare(points, series[key])
        comparisons[str(key)] = result
        conflicts += incompatible
    report = {
        "model": "gazflow-e08-srd156-v1", "source_sha256": DIGESTS,
        "baseline_dataset": 569, "baseline_rows": len(points), "omitted_tail": len(raw) - stop,
        "comparisons": comparisons,
        "excluded_pressure_bands_pa_abs": [list(pair) for pair in conflicts],
    }
    return Model(points, conflicts), report


def diagnose(row, model):
    """No positive or negative claim without a sealed model and qualified humidity."""
    result = {"free_water": "indeterminate", "hydrate": "indeterminate"}

    def stop(reason):
        return {**result, "reason": reason}

    if model is None:
        return stop("model_unavailable")
    if isinstance(row, dict) and "water_dew_point_k" not in row:
        return stop("missing_humidity")
    if not isinstance(row, dict) or set(row) != FIELDS:
        return stop("missing_or_unexpected_field")
    fractions = row["dry_mole_fractions"]
    if (fractions != {"CH4": 1.0} or not number(fractions["CH4"])
            or row["aqueous_phase"] != "pure_water"):
        return stop("unsupported_composition")
    if not isinstance(row["humidity_source"], str) or not row["humidity_source"].strip():
        return stop("missing_humidity_source")
    if not all(number(row[k]) for k in NUMERIC):
        return stop("invalid_measurement")
    p, up = row["pressure_pa_abs"], row["pressure_uncertainty_pa"]
    t, ut = row["temperature_k"], row["temperature_uncertainty_k"]
    dew, ud = row["water_dew_point_k"], row["dew_point_uncertainty_k"]
    if min(up, ut, ud) <= 0 or p <= up or p != row["dew_pressure_pa_abs"]:
        return stop("invalid_uncertainty_or_dew_pressure")
    points = model.points
    if min(t - ut, dew - ud) < points[0].t or max(t + ut, dew + ud) > points[-1].t:
        return stop("outside_temperature_range")
    band = bracket(points, p, up)
    if band is None:
        return stop("outside_pressure_range")
    if any(not (below(p + up, lo) or below(hi, p - up)) for lo, hi in model.conflicts):
        return stop("conflicting_reference")
    result.update(baseline_rows=[band.left.index, band.right.index],
                  equilibrium_estimate_k=band.interpolated_k,
                  equilibrium_bracket_k=[band.low_k, band.high_k])
    # Require a liquid dew point above the possible hydrate region on cooling.
    if not below(band.high_k, dew - ud):
        return stop("liquid_dew_point_not_separated_from_hydrate")
    if below(t + ut, dew - ud):
        result["free_water"] = "condensation_possible"
    elif below(dew + ud, t - ut):
        result["free_water"] = "above_dew_point"
    else:
        return stop("dew_point_overlap")
    if below(t + ut, band.low_k):
        result["hydrate"] = "possible"
    elif below(band.high_k, t - ut):
        result["hydrate"] = "above_boundary"
    else:
        return stop("hydrate_boundary_overlap")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=CACHE)
    parser.add_argument("--fetch", action="store_true", help="download missing NIST files only")
    parser.add_argument("--cases", type=Path, help="JSON object mapping location labels to states")
    args = parser.parse_args()
    try:
        model, summary = load(args.cache, args.fetch)
    except (OSError, ValueError) as error:
        model, summary = None, {"error": str(error)}
    if args.cases:
        data = args.cases.read_bytes()
        try:
            states = json.loads(data, object_pairs_hook=unique_fields)
        except ValueError as error:
            parser.error(str(error))
        if not isinstance(states, dict) or not states:
            parser.error("expected a nonempty object mapping locations to states")
        summary["cases_sha256"] = sha256(data).hexdigest()
        summary["diagnostics"] = {name: diagnose(row, model) for name, row in states.items()}
    print(json.dumps(summary, indent=2, allow_nan=False))
    return 0 if model is not None else 1


if __name__ == "__main__":
    sys.exit(main())
