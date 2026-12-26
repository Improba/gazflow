"""Conduction cylindrique, marche imposée. Python standard, sans GazFlow."""

import argparse
import cmath
import json
import math
from pathlib import Path

# Rayons interne et externe, conductivité, capacité volumique, contact extérieur.
LAYERS = (
    (0.300, 0.312, 45.0, 3_600_000, 0.001),
    (0.312, 0.316, 0.4, 1_500_000, 0.003),
    (0.316, 1.500, 1.6, 2_100_000, 0.0),
)
FILM = 8.0
JUMP = 20.0
TIMES = (3600, 86400, 604800, 2592000)


def admittances(s, refinement):
    """Réponse à une unité de température du gaz dans le domaine de Laplace."""
    # T = écart à l'état initial, q = puissance par mètre vers les grands rayons.
    # Fixer q au loin à 1 est une normalisation provisoire du système linéaire.
    temp, flux = 0j, 1 + 0j
    for inner, outer, conductivity, capacity, contact in reversed(LAYERS):
        temp += contact * flux / (math.tau * outer)
        a = -1 / (math.tau * conductivity)
        b = -s * math.tau * capacity
        # Pas radial borné à la fois par l'épaisseur et la longueur de diffusion.
        count = refinement * max(16, math.ceil((outer - inner) * abs(a * b) ** 0.5))
        dr = (inner - outer) / count
        for i in range(count):
            r = outer + i * dr
            mid = r + dr / 2
            t1, q1 = a * flux / r, b * r * temp
            t2 = a * (flux + dr * q1 / 2) / mid
            q2 = b * mid * (temp + dr * t1 / 2)
            t3 = a * (flux + dr * q2 / 2) / mid
            q3 = b * mid * (temp + dr * t2 / 2)
            t4 = a * (flux + dr * q3) / (r + dr)
            q4 = b * (r + dr) * (temp + dr * t3)
            temp += dr * (t1 + 2 * t2 + 2 * t3 + t4) / 6
            flux += dr * (q1 + 2 * q2 + 2 * q3 + q4) / 6
    gas = temp + flux / (math.tau * LAYERS[0][0] * FILM)
    return flux / gas, 1 / gas


def contour(time_s, nodes):
    """Quadrature symétrique sur le contour de Talbot, moitié supérieure."""
    scale = 0.4 * nodes / time_s
    yield scale, 0.5 * math.exp(scale * time_s) * scale / nodes
    for j in range(1, nodes):
        angle = math.pi * j / nodes
        cot = 1 / math.tan(angle)
        s = scale * angle * (cot + 1j)
        weight = (1 + 1j * (angle * (1 + cot * cot) - cot)) * scale / nodes
        yield s, cmath.exp(s * time_s) * weight


def response(time_s, nodes, refinement):
    terms = list(contour(time_s, nodes))
    # Contrôles de l'inversion seule, indépendants du circuit.
    assert abs(math.fsum((w / s).real for s, w in terms) - 1) < 1e-8
    assert abs(math.fsum((w / s**2).real for s, w in terms) / time_s - 1) < 1e-8
    samples = []
    for s, weight in terms:
        gas, far = admittances(s, refinement)
        samples.append([((weight * JUMP / s) * x).real for x in (gas, far, gas / s, far / s)])
    return list(map(math.fsum, zip(*samples)))


def reference():
    # À fréquence nulle les deux flux se déduisent de la résistance exacte.
    resistance = 1 / (math.tau * LAYERS[0][0] * FILM)
    for inner, outer, conductivity, _, contact in LAYERS:
        resistance += math.log(outer / inner) / (math.tau * conductivity)
        resistance += contact / (math.tau * outer)
    for gain in admittances(0j, 32):
        assert abs(gain * resistance - 1) < 1e-10
    results = []
    for time_s in TIMES:
        values = response(time_s, 24, 32)
        for label, nodes, ref in [("contour", 20, 32), ("rayon", 24, 16)]:
            check = response(time_s, nodes, ref)
            errors = [abs(a - b) for a, b in zip(values, check)]
            power = max(errors[:2])
            energy = max(errors[2:]) / values[2]
            print(f"{time_s:7d} s {label:7s}   {power:.3e} W/m   {energy:.3e} relatif")
            assert power < 1e-4 and energy < 1e-6
        results.append(dict(time_s=time_s, gas_w_m=values[0], far_w_m=values[1],
                            gas_j_m=values[2], far_j_m=values[3]))
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="remplacer la référence")
    args = parser.parse_args()
    path = Path(__file__).with_suffix(".json")
    results = reference()
    if args.write:
        path.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    else:
        saved = json.loads(path.read_text(encoding="utf-8"))
        for current, expected in zip(results, saved, strict=True):
            assert current["time_s"] == expected["time_s"]
            for key in ("gas_w_m", "far_w_m", "gas_j_m", "far_j_m"):
                assert math.isclose(current[key], expected[key], abs_tol=1e-7, rel_tol=1e-9)
