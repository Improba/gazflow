"""Audit the fixed paired GERG grid using decimal inversion of the forward pressure."""
import argparse
from decimal import Decimal as D, localcontext
from hashlib import sha256
import json
from math import fsum, inf, isfinite, nextafter, ulp
from pathlib import Path

from precision import coefficients, equation

GASES = ("methane_pur", "gaz_h")
TEMPERATURES = (265., 280.15, 305.15, 325., 345.15)
PRESSURES = (125, 1250, 2500, 3750, 6250, 7500, 8750, 12500, 17500, 22500)


def require(ok, label):
    if not ok:
        raise ValueError(label)


def grid():
    for gas in GASES:
        for t in TEMPERATURES:
            for kpa in PRESSURES:
                p = kpa * 1000.
                for pa in (nextafter(p, -inf), p, nextafter(p, inf)):
                    yield gas, t, pa


def read(raw):
    rows = [json.loads(line) for line in raw.splitlines()]
    require(len(rows) == 3 * len(GASES) * len(TEMPERATURES) * len(PRESSURES), "grid size")
    for key, row in zip(grid(), rows, strict=True):
        require((row["preset"], row["temperature_k"], row["pressure_pa"]) == key, "grid order")
        for field in ("m_g_mol", "d_mol_l", "slope", "raw_kg_m3", "current_kg_m3", "forward_kpa"):
            require(isfinite(row[field]) and row[field] > 0, field)
        d, m, p = row["d_mol_l"], row["m_g_mol"], row["pressure_pa"]
        require(d * m == row["raw_kg_m3"], "raw conversion")
        # Emulate both fused operations with binary inputs and a single rounding.
        with localcontext() as ctx:
            ctx.prec = 100
            correction = row["slope"] * float(D(p) - 1000 * D(row["forward_kpa"]))
            require(abs(correction) <= 2**-26 * (d*m), "ill-conditioned state on gas grid")
            expected = float(D(d) * D(m) + D(correction))
            require(expected == row["current_kg_m3"], "refined conversion")
    return rows


def invert(pressure, p):
    # Decimal secant, starting at fixed densities unrelated to the Rust results.
    a, b = D(0), D(300)
    fa, fb = pressure(a) - p, pressure(b) - p
    require(fa < 0 < fb, "outside gas bracket")
    for _ in range(32):
        rho = b - fb * (b-a) / (fb-fa)
        require(0 < rho < 300, "secant outside bracket")
        error = pressure(rho) - p
        if abs(error) < D("1e-30"):
            h = D("1e-12")
            slope = 2 * h / (pressure(rho+h) - pressure(rho-h))
            require(slope > 0, "unstable root")
            return rho, slope
        a, b, fa, fb = b, rho, fb, error
    raise ArithmeticError("secant did not converge")


def references(c, digits):
    with localcontext() as ctx:
        ctx.prec = digits
        for gas in GASES:
            for t in TEMPERATURES:
                pressure, _ = equation(c, D(t), methane=gas == "methane_pur")
                for kpa in PRESSURES:
                    p = kpa * 1000.
                    root, slope = invert(pressure, D(p))
                    for pa in (nextafter(p, -inf), p, nextafter(p, inf)):
                        rho = root + slope * (D(pa) - D(p))
                        require(abs(pressure(rho) - D(pa)) < D("1e-19"), "neighbor pressure")
                        yield rho, slope


def summarize(rows, before, after):
    require(len(rows) == len(before) == len(after) > 0, "group size")

    def worst(errors):
        i = max(range(len(rows)), key=errors.__getitem__)
        return dict(error_ulp=errors[i], temperature_k=rows[i]["temperature_k"],
                    pressure_pa=rows[i]["pressure_pa"])

    comparisons = list(zip(before, after))
    increases = [b-a for a, b in comparisons]
    return dict(count=len(rows), before_mean_ulp=fsum(before)/len(before),
                after_mean_ulp=fsum(after)/len(after),
                improved=sum(a > b for a, b in comparisons),
                unchanged=sum(a == b for a, b in comparisons),
                worse=sum(a < b for a, b in comparisons),
                before_worst=worst(before), after_worst=worst(after),
                largest_increase=worst(increases) if max(increases) > 0 else None)


def evaluate(rows, refs):
    report = {}
    for gas in GASES:
        pairs = [(r, ref) for r, ref in zip(rows, refs, strict=True) if r["preset"] == gas]
        centers, neighbors = [], []
        before, after, dx_before, dx_after, slopes = [], [], [], [], []
        old_down = new_down = 0
        for i in range(1, len(pairs), 3):
            center, (rho, slope) = pairs[i]
            centers.append(center)
            step = D(ulp(float(rho)))
            before.append(float(abs(D(center["raw_kg_m3"])-rho)/step))
            after.append(float(abs(D(center["current_kg_m3"])-rho)/step))
            slopes.append(float(abs(D(center["slope"])/slope - 1)))
            for j in (i-1, i+1):
                neighbor, (ref, _) = pairs[j]
                neighbors.append(neighbor)
                expected = ref-rho
                old = D(neighbor["raw_kg_m3"])-D(center["raw_kg_m3"])
                new = D(neighbor["current_kg_m3"])-D(center["current_kg_m3"])
                dx_before.append(float(abs(old-expected)/step))
                dx_after.append(float(abs(new-expected)/step))
                old_down += old * expected < 0
                new_down += new * expected < 0
        report[gas] = dict(centers=summarize(centers, before, after),
                           increments=summarize(neighbors, dx_before, dx_after),
                           negative_steps_before=old_down, negative_steps_after=new_down,
                           max_relative_slope_error=max(slopes))
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("journal", type=Path)
    args = parser.parse_args()
    raw = args.journal.read_bytes()
    rows = read(raw)
    c = coefficients(args.archive)
    refs = list(references(c, 50))
    for (r, s), (r2, s2) in zip(refs, references(c, 70), strict=True):
        require(abs(r-r2) < D("1e-30") and abs(s-s2) < D("1e-30"), "decimal precision")
    result = evaluate(rows, refs)
    ok = all(g[k]["after_mean_ulp"] < g[k]["before_mean_ulp"]
             for g in result.values() for k in ("centers", "increments"))
    print(json.dumps(dict(journal_sha256=sha256(raw).hexdigest(),
                          smaller_means=ok, results=result), allow_nan=False, indent=2))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
