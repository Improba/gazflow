"""Generate the B05 reference from characteristics, with no GazFlow dependency."""

import json
import math
from pathlib import Path


def generate(case):
    length = case["length_m"]
    area = math.pi * case["diameter_m"] ** 2 / 4
    chi = case["temperature_k"] * case["gas_constant_j_kg_k"]
    sound = math.sqrt(chi)
    base = case["pressure_pa_abs"]
    amplitude = case["perturbation_pa"]
    wave_number = math.pi / (2 * length)
    angular = wave_number * sound
    period = 4 * length / sound
    # Characteristic transport at Courant number 1. Reflection at the pressure
    # boundary inverts the pressure variation. Reflection at the closed end
    # preserves it. This uses neither the box scheme nor a Newton solver.
    cells = 64
    dt = length / cells / sound
    spacing = case["output_interval_s"]
    report_every = round(spacing / dt)
    if report_every <= 0 or not math.isclose(report_every * dt, spacing, abs_tol=1e-12):
        raise ValueError("Grille d'échantillonnage incompatible avec la translation")
    right = [amplitude * math.sin(math.pi * index / (2 * cells)) for index in range(cells + 1)]
    left = right.copy()
    rows = []
    for step in range(1, round(period / dt) + 1):
        right, left = [0.0, *right[:-1]], [*left[1:], 0.0]
        right[0] = -left[0]
        left[-1] = right[-1]
        if step % report_every:
            continue
        time = step * dt

        def pressure(index):
            return base + (right[index] + left[index]) / 2

        def flow(index):
            return area * (right[index] - left[index]) / (2 * sound)

        half = cells // 2
        # The integral of the exact sinusoid gives the continuum gas mass.
        stock = area / chi * (base * length + amplitude / wave_number * math.cos(angular * time))
        values = [pressure(half), pressure(-1), flow(0), flow(half), stock]
        expected = [
            base + amplitude * math.sin(wave_number * length / 2) * math.cos(angular * time),
            base + amplitude * math.cos(angular * time),
            -area * amplitude / sound * math.sin(angular * time),
            -area * amplitude / sound * math.cos(wave_number * length / 2) * math.sin(angular * time),
        ]
        if any(abs(a - b) > 1e-8 for a, b in zip(values[:4], expected, strict=True)):
            raise ValueError(f"Translation caractéristique incohérente à {time} s")
        rows.append({"time_s": time, "values": [round(value, 9) for value in values]})
    return rows


if __name__ == "__main__":
    case_file = Path(__file__).with_name("onde-cas.json")
    print(json.dumps(generate(json.loads(case_file.read_text(encoding="utf-8"))), indent=2))
