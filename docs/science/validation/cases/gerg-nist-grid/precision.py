"""Rebuild local density and slope references from locked GERG coefficients."""
import argparse
import ast
from decimal import Decimal as D, localcontext
from hashlib import sha256
from math import inf, nextafter
from pathlib import Path
import re
import tarfile


# Molar densities, mol/L, from the original aga8 logarithmic inversion.
# Entries at each pressure are ordered as previous, center, next in binary64.
PROBES = {
    4999994.25: (2.327827365417445, 2.3278273654174453, 2.3278273654174413),
    5000000.125: (2.3278304014157247, 2.3278304014157256, 2.327830401415726),
    5000032.5: (2.327847131717173, 2.3278471317171783, 2.3278471317171787),
}


def coefficients(archive):
    expected = "6b23f2dc2a9f68008dc6519f23d917d72a6a41f8a84111c0a4291531c682709d"
    if sha256(archive.read_bytes()).hexdigest() != expected:
        raise ValueError("expected aga8 0.6.1 as pinned in Cargo.lock")
    with tarfile.open(archive, "r:gz") as src:
        text = src.extractfile("aga8-0.6.1/src/gerg2008const.rs").read().decode()
    text = re.sub(r"//[^\n]*", "", text)
    # Keep the actual binary64 coefficients, independently of decimal formatting.
    def convert(value):
        if isinstance(value, list):
            return [convert(v) for v in value]
        return D(value) if isinstance(value, float) else value

    return {k: convert(ast.literal_eval(expr))
            for k, expr in re.findall(r"const (\w+): [^=]+ = (.*?);", text, re.S)}


def equation(c, temperature, *, methane=False):
    # GERG TM15, NIST1, the public GazH preset in component order.
    fractions = (96522, 260, 596, 1819, 460, 98, 101, 47, 32, 66)
    x = {1: D(1)} if methane else {i: D(n / 100001) for i, n in enumerate(fractions, 1)}
    mass = sum(a * c["MMI_GERG"][i] for i, a in x.items())
    pairs = [(i, j) for i in x for j in x if i <= j]

    def reducing(name):
        g, b = c["G" + name + "IJ"], c["B" + name + "IJ"]
        return sum((1 if i == j else 2) * x[i] * x[j] * (x[i] + x[j])
                   * g[i][j] / (b[i][j] * x[i] + x[j]) for i, j in pairs)

    volume, tau = reducing("V"), reducing("T") / temperature
    # Residual Helmholtz terms at fixed T: A * delta**n * exp(sum b_k delta**k).
    terms = []
    for i, a in x.items():
        for k in range(1, c["KPOL"][i] + c["KEXP"][i] + 1):
            coef = a * c["NOIK"][i][k] * tau ** c["TOIK"][i][k]
            power = c["COIK"][i][k]
            terms.append((coef, c["DOIK"][i][k], [(power, -1)] if power else []))
    for i, j in pairs:
        m = c["MNUMB"][i][j]
        if i == j or m <= 0:
            continue
        for k in range(1, c["KPOLIJ"][m] + c["KEXPIJ"][m] + 1):
            coef = x[i] * x[j] * c["FIJ"][i][j] * c["NIJK"][m][k] * tau ** c["TIJK"][m][k]
            poly = []
            if k > c["KPOLIJ"][m]:
                coef *= c["GIJK"][m][k].exp()
                poly = [(1, c["EIJK"][m][k]), (2, c["CIJK"][m][k])]
            terms.append((coef, c["DIJK"][m][k], poly))

    def pressure(rho):
        delta = rho / mass * volume
        z = D(1)
        factors = {}
        for a, n, poly in terms:
            value = a * delta ** n
            if poly:
                key = tuple(poly)
                if key not in factors:
                    factors[key] = sum(b * delta ** k for k, b in poly).exp()
                value *= factors[key]
            z += value * (n + sum(k * b * delta ** k for k, b in poly))
        return 1000 * c["RGERG"] * temperature * rho / mass * z

    return pressure, mass


def solve(pressure, p):
    # Bracket only the three local gas states, no claim of global phase selection.
    lo, hi = D(39), D(40)
    if not pressure(lo) < p < pressure(hi):
        raise ValueError("density outside bracket")
    for _ in range(12):
        a, b = pressure(lo), pressure(hi)
        rho = lo + (p - a) * (hi - lo) / (b - a)
        error = pressure(rho) - p
        if abs(error) < D("1e-30"):
            h = D("1e-12")
            return float(rho), float(2 * h / (pressure(rho+h) - pressure(rho-h)))
        if error < 0:
            lo = rho
        else:
            hi = rho
    raise ArithmeticError("density did not converge")


def references(c, digits):
    with localcontext() as ctx:
        ctx.prec = digits
        pressure, mass = equation(c, D(288.15))
        results = []
        for center, densities in PROBES.items():
            neighbors = (nextafter(center, -inf), center, nextafter(center, inf))
            for p, d in zip(neighbors, densities, strict=True):
                defect = pressure(D(d) * mass) - D(p)
                results.append((p, *solve(pressure, D(p)), float(defect)))
        return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    data = coefficients(parser.parse_args().archive)
    points = references(data, 50)
    if points != references(data, 70):
        raise ArithmeticError("references differ after rounding to binary64")
    print("p_pa, rho_kg_m3, drho_dp_kg_m3_pa, initial_pressure_defect_pa")
    for point in points:
        print(point)
