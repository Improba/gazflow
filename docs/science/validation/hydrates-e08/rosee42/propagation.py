"""E08 hors ligne. Substitution de rosée et contrôle de refus du mélange."""
import argparse
from dataclasses import asdict, dataclass
from itertools import pairwise, product
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[4] / "scripts/hydrates-e08"))
sys.path.insert(0, str(HERE.parent / "rosee"))
import equilibrium as e08

CH4 = {"CH4": 1.0}
LOCAL_UT = 0.1


@dataclass(frozen=True)
class Sample:
    source: str
    pressure_pa_abs: int
    pressure_halfwidth_pa: int
    temperature_k: float
    temperature_halfwidth_k: float
    water_ppm_mol: float


SAMPLES = (
    Sample("10.1021/je049615s, table 5", 4_374_000, 1_500, 283.0, 0.07, 313.0),
    Sample("Haghighi 2009, table 5.3", 6_890_000, 30_000, 283.65, 0.10, 237.8),
)


def diagnosis(model, p, up, t, dew, ud, gas=CH4):
    result = e08.diagnose({
        "pressure_pa_abs": p, "pressure_uncertainty_pa": up,
        "temperature_k": t, "temperature_uncertainty_k": LOCAL_UT,
        "water_dew_point_k": dew, "dew_point_uncertainty_k": ud,
        "dew_pressure_pa_abs": p, "humidity_source": "R23 offline sensitivity only",
        "dry_mole_fractions": gas, "aqueous_phase": "pure_water",
    }, model)
    return {key: result[key] for key in ("free_water", "hydrate", "reason") if key in result}


def partition(model, sample, inferred, width):
    """États constants entre deux contacts. Les points isolés ont une largeur nulle."""
    p, up = sample.pressure_pa_abs, sample.pressure_halfwidth_pa
    obs, u = sample.temperature_k, sample.temperature_halfwidth_k
    band = e08.bracket(model.points, p, up)
    low = model.points[0].t + LOCAL_UT
    high = model.points[-1].t - LOCAL_UT
    contacts = (band.low_k - LOCAL_UT, band.high_k + LOCAL_UT,
                obs - u - LOCAL_UT, obs + u + LOCAL_UT,
                inferred - width - LOCAL_UT, inferred + width + LOCAL_UT)
    borders = sorted({low, high, *(t for t in contacts if low < t < high)})
    opposite = lost_possible = 0.0
    intervals = []
    for left, right in pairwise(borders):
        mid = (left + right) / 2
        ref = diagnosis(model, p, up, mid, obs, u)
        alt = diagnosis(model, p, up, mid, inferred, width)
        if {ref["free_water"], alt["free_water"]} == {"condensation_possible", "above_dew_point"}:
            opposite += right - left
        if ref["hydrate"] == "possible" and alt["hydrate"] == "indeterminate":
            lost_possible += right - left
        intervals.append({"open_interval_k": [left, right], "reference": ref, "substitution": alt})
    return {"substitution_halfwidth_k": width, "opposite_water_width_k": opposite,
            "lost_hydrate_possible_width_k": lost_possible, "segments": intervals}


def matching_ppm(temperature, target, ppm):
    """Inverser le prototype en teneur. Ne jamais extrapoler une racine absente."""
    lo, hi = 0.7 * ppm, 1.8 * ppm

    a, b = temperature(lo), temperature(hi)
    if a is None or b is None or not a <= target <= b:
        return None
    for _ in range(28):
        mid = (lo + hi) / 2
        value = temperature(mid)
        if value is None:
            return None
        if value < target:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def methane(model, calculate, sample):
    p, up = sample.pressure_pa_abs, sample.pressure_halfwidth_pa
    obs, u = sample.temperature_k, sample.temperature_halfwidth_k
    ppm = sample.water_ppm_mol
    band = e08.bracket(model.points, p, up)
    if band is None or not e08.below(band.high_k, obs - u):
        raise ValueError("Équilibre hors encadrement ou phases non séparées")
    check = diagnosis(model, p, up, obs, obs, u)
    if check.get("reason") != "dew_point_overlap":
        raise ValueError(f"Référence refusée avant la comparaison à la rosée, {check}")
    cases = []
    for dp, factor in product((-up, 0, up), (0.9, 1.0, 1.1)):
        t = calculate(p + dp, ppm * factor)
        cases.append({"pressure_pa_abs": p + dp, "water_ppm_mol": ppm * factor,
                      "calculated_k": t})
    nominal = cases[4]["calculated_k"]
    result = {
        "sample": asdict(sample), "hydrate_bracket_k": [band.low_k, band.high_k],
        "reference_clearance_k": obs - u - band.high_k,
        "scenarios": cases, "nominal_k": nominal,
        "complete": all(case["calculated_k"] is not None for case in cases),
    }
    if nominal is None:
        return result
    match = matching_ppm(lambda x: calculate(p, x), obs, ppm)
    result.update(residual_k=nominal - obs, matching_ppm_mol=match,
                  matching_change_percent=100 * (match / ppm - 1) if match else None,
                  nominal_clearance_k=nominal - u - band.high_k,
                  same_halfwidth=partition(model, sample, nominal, u))
    if result["complete"]:
        values = [case["calculated_k"] for case in cases]
        extra = max(abs(t - nominal) for t in values)
        result.update(scenario_span_k=[min(values), max(values)],
                      expanded_clearance_k=nominal - u - extra - band.high_k,
                      expanded=partition(model, sample, nominal, u + extra))
    return result


def mixtures(model):
    # Burgass et al. (2021), tables 3 and 6. Never use ppmV to infer a liquid dew point.
    gas = {"N2": 0.07, "CH4": 0.8413, "C2H6": 0.0467,
           "C3H8": 0.0234, "C4H10": 0.0093, "C5H12": 0.0093}
    t, up, dew, ud = 283.1, 30_000, 283.7, 0.1
    rows = []
    for p, ppmv, phase in (
        (760_000, 1645, "liquid"), (1_350_000, 925, "liquid"), (2_560_000, 515, "liquid"),
        (3_560_000, 404, "hydrate"), (5_000_000, 287, "hydrate"),
        (6_930_000, 217, "hydrate"), (13_970_000, 143, "hydrate"),
    ):
        band = e08.bracket(model.points, p, up)
        row = {"pressure_pa_abs": p, "water_ppmv": ppmv, "observed_condensed_phase": phase,
               "as_reported_composition": diagnosis(model, p, up, t, dew, ud, gas),
               "forced_pure_methane": diagnosis(model, p, up, t, dew, ud)}
        if band:
            row.update(methane_bracket_k=[band.low_k, band.high_k],
                       methane_hot_side_gap_k=t - LOCAL_UT - band.high_k)
        rows.append(row)
    return {"source": "10.1016/j.fluid.2020.112873, tables 3 and 6", "dry_mole_fractions": gas,
            "temperature_k": t, "pressure_halfwidth_pa": up,
            "synthetic_dew_point_k": dew, "synthetic_dew_halfwidth_k": ud, "rows": rows}


def run(cache):
    from rosee import LiquidDew, content

    model, source = e08.load(cache)
    dew = LiquidDew()

    def calculate(pressure_pa, ppm):
        return dew.temperature(pressure_pa, content(ppm / 1e6))

    return {"source_sha256": source["source_sha256"], "excluded_pressure_bands_pa_abs": model.conflicts,
            "local_temperature_halfwidth_k": LOCAL_UT, "prototype": "HEOS CoolProp 8.1.0",
            "methane": [methane(model, calculate, sample) for sample in SAMPLES],
            "natural_gas": mixtures(model)}


def rounded(obj):
    if isinstance(obj, dict):
        return {key: rounded(value) for key, value in obj.items()}
    if isinstance(obj, (tuple, list)):
        return [rounded(v) for v in obj]
    return round(obj, 6) if isinstance(obj, float) else obj


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    print(json.dumps(rounded(run(parser.parse_args().cache)), indent=2, allow_nan=False))
