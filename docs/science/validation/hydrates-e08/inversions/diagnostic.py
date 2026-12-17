"""SRD 156 local audit, exact decimal inputs, no network or model dependency."""
import argparse
from dataclasses import dataclass
from decimal import Decimal as D
from hashlib import sha256
import json
from pathlib import Path

DIGESTS = {
    "dataset_jsons.json": "01a0bc1d2c984c9c1d9eea39b6f57b9b6fe1730c977da3d308bae6ab16407141",
    "references_jsons.json": "660314d848805ba1a544637c5f354b80603ebd147dd3615b29c35cd615d1d734",
}
SERIES = {569: (167, 30, "Nixdorf"), 446: (145, 10, "Yang"),
          477: (152, 10, "Yang"), 1006: (279, 13, "Deaton")}


@dataclass(frozen=True)
class Box:
    series: int
    row: int
    p: D  # kPa
    dp: D
    t: D  # K
    dt: D

    @property
    def pressure(self):
        return self.p - self.dp, self.p + self.dp

    @property
    def temperature(self):
        return self.t - self.dt, self.t + self.dt

    @property
    def label(self):
        return f"{self.series}:{self.row}"


def sealed(folder, name):
    payload = (folder / name).read_bytes()
    if sha256(payload).hexdigest() != DIGESTS[name]:
        raise ValueError(f"{name} digest differs")
    return json.loads(payload, parse_float=D)


def read(folder):
    selected = {}
    docs = {r["refid"]: r for r in sealed(folder, "references_jsons.json")}
    for dataset in sealed(folder, "dataset_jsons.json"):
        key = dataset["dsetid"]
        if key not in SERIES:
            continue
        ref, count, surname = SERIES[key]
        if (key in selected or dataset["refid"] != ref
                or not docs[ref]["author_list"][0]["fullnm"].startswith(surname + ",")
                or sorted(dataset["GHPhaseList"]) != ["A", "G", "GH"]
                or sorted((c["cid"], c["preferred_name"]) for c in dataset["GHSample"])
                != [(4, "water"), (15, "methane")]
                or len(dataset["GHTP"]) != count):
            raise ValueError(f"unverified series {key}")
        points = []
        for i, raw in enumerate(dataset["GHTP"], 1):
            box = Box(key, i, *(D(raw[k]) for k in
                      ("pressure", "press_uncert", "temperature", "temp_uncert")))
            if (raw["GHComposition"] or raw["GHProp"] is not None
                    or not 0 < box.dp < box.p or not 0 < box.dt < box.t):
                raise ValueError(f"unverified fields {box.label}")
            points.append(box)
        selected[key] = points
    if selected.keys() != SERIES.keys():
        raise ValueError("incomplete set")
    return selected


def inversion(a, b):
    """A forced pressure order and a strictly opposite temperature order."""
    first, last = sorted((a, b), key=lambda x: x.p)
    pressure_gap = last.pressure[0] - first.pressure[1]
    temperature_gap = first.temperature[0] - last.temperature[1]
    if pressure_gap > 0 and temperature_gap > 0:
        return {"lower_pressure_row": first.label, "higher_pressure_row": last.label,
                "gap_kpa": str(pressure_gap), "opposite_gap_k": str(temperature_gap)}
    return None


def audit(data):
    base = data[569][:15]
    for i, (low, high) in enumerate(zip(data[569], data[569][1:]), 1):
        if low.pressure[1] >= high.pressure[0] or low.temperature[1] >= high.temperature[0]:
            if i != 16:
                raise ValueError("reference branch changed")
            break
    else:
        raise ValueError("missing first unresolved pair")
    first = base[0].pressure[1]
    last = base[-1].pressure[0]
    # A recorded dew interval cannot lie above the last row's upper bound.
    dew_limit = base[-2].pressure[0]
    cold_limit = base[1].pressure[1]
    if [(x.p, x.dp, x.t) for x in data[446]] != [(x.p, x.dp, x.t) for x in data[477]]:
        raise ValueError("the two Yang series no longer share the coordinates")
    witnesses = data[446] + data[1006]
    covered = [w for w in witnesses if w.pressure[0] >= first and w.pressure[1] <= last]
    conflicts = []
    windows = []
    for w in covered:
        violations = [v for a in base if (v := inversion(w, a))]
        if not violations:
            continue
        left = max((a for a in base if a.pressure[1] <= w.pressure[0]), key=lambda x: x.p)
        right = min((a for a in base if a.pressure[0] >= w.pressure[1]), key=lambda x: x.p)
        window = (left.pressure[0], right.pressure[1])
        windows.append(window)
        alt = data[477][w.row-1] if w.series == 446 else None
        a = max((x for x in base if x.p <= w.p), key=lambda x: x.p)
        b = min((x for x in base if x.p >= w.p), key=lambda x: x.p)
        error = a.t - w.t if a.p == b.p else a.t + (w.p - a.p)*(b.t-a.t)/(b.p-a.p) - w.t
        conflicts.append({
            "sample": w.label, "inversions": violations,
            "same_coordinates_in_477": [v for x in base if (v := inversion(alt, x))] if alt else [],
            "interpolation_residual_k": str(error.quantize(D("0.000001"))),
            "enclosing_rows": [left.label, right.label],
            "pressure_window_pa_abs": [int(v * 1000) for v in window],
            "temperature_window_k": [str(left.temperature[0]), str(right.temperature[1])],
        })
    masked = [w for w in covered if any(w.pressure[1] >= lo and w.pressure[0] <= hi
                                        for lo, hi in windows)]
    return {
        "source_sha256": DIGESTS, "independent_count": len(witnesses),
        "covered_count": len(covered), "outside": [w.label for w in witnesses if w not in covered],
        "conflicts": conflicts, "covered_rows_touching_masks": [w.label for w in masked],
        "covered_and_unmasked_count": len(covered) - len(masked),
        "pressure_interval_domain_kpa": [str(first), str(last)],
        "dew_separation_impossible_if_upper_pressure_exceeds_kpa": str(dew_limit),
        "unmasked_rows_above_dew_limit": [w.label for w in covered if w not in masked
                                            and w.pressure[1] > dew_limit],
        "cold_side_impossible_if_lower_pressure_below_kpa": str(cold_limit),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    print(json.dumps(audit(read(parser.parse_args().cache)), indent=2, allow_nan=False))
