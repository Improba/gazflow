"""Confront an isolated adiabatic vessel with a closed solution and two measured runs."""
import argparse
import json
from math import asinh, pi, sqrt
from pathlib import Path
from statistics import fmean
import subprocess

HERE = Path(__file__).resolve().parent
GAMMA = 1.4
R = 287.053
T0 = 298.15
P0 = 1e6
C0 = sqrt(GAMMA * R * T0)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def run(binary, volume, diameter, ratio, dates, dt, thermal="adiabatic"):
    area = pi * (diameter / 2)**2
    scale = volume / (area * C0)
    times = sorted(set(dates))
    segments = [dict(until_s=t * scale, area_start_m2=area, area_end_m2=area,
                     back_pressure_pa_abs=P0 * ratio) for t in times if t > 0]
    study = dict(thermal=thermal, volume_m3=volume, gas_constant_j_kg_k=R, gamma=GAMMA,
                 pressure_pa_abs=P0, temperature_k=T0, max_step_s=scale * dt, segments=segments)
    data = json.loads(subprocess.check_output([binary], input=json.dumps(study).encode()))
    rows = data["states"]
    require(data["model"] == f"ideal-{thermal}-vessel/v1" and len(rows) == len(segments), "incomplete run")
    pressures = {0.: 1.}
    last = 1.
    energy = P0*volume/(GAMMA-1)
    for t, row in zip((t for t in times if t > 0), rows, strict=True):
        p = row["pressure_pa_abs"] / P0
        require(ratio - 1e-14 <= p <= last and abs(row["time_s"] - t*scale) < 1e-10, "bad trajectory")
        energy += row["wall_heat_j"] - row["discharged_energy_j"]
        require(abs(energy - row["internal_energy_j"]) < 1e-8, "energy mismatch")
        pressures[t] = last = p
    events = [next(row[k] for row in rows if row[k] is not None) / scale
              for k in ("sonic_end_s", "equalization_s")]
    require(0 < events[0] < events[1] <= times[-1], "invalid transition")
    return pressures, events


def analytic(t, ratio):
    # Air, gamma = 7/5. Invert the subsonic primitive by bisection.
    critical = ratio * 1.2**3.5
    k = (5/6)**3 / 5
    transition = (critical**(-1/7) - 1) / k
    factor = sqrt(5) * ratio**(-1/7)

    def integral(z):
        return (z * sqrt(1 + z*z) * (2*z*z + 5) + 3*asinh(z)) / 8

    lo, hi = 0., sqrt(.2)
    end = transition + factor * integral(hi)
    if t <= transition:
        p = (1 + k*t)**(-7)
    else:
        for _ in range(60):
            mid = (lo + hi) / 2
            if end - factor * integral(mid) > t:
                lo = mid
            else:
                hi = mid
        p = ratio * (1 + lo*lo)**3.5
    return p, transition, end


def example(binary):
    volume, diameter, ratio = .05, .005, .101325
    scale = volume / (pi * (diameter / 2)**2 * C0)
    table = [(.16910, 9.8157), (.33820, 9.6353), (16.572, 1.9755), (16.741, 1.9465),
             (16.910, 1.9180), (16.964, 1.9090), (17.019, 1.9000), (26.942, 1.0234),
             (26.997, 1.0225), (27.051, 1.0217), (27.593, 1.0132)]
    stamps = [s / scale for s, _ in table]
    pressures, events = run(binary, volume, diameter, ratio, stamps + [5.], .0025)
    errors = [(pressures[t] - analytic(t, ratio)[0]) * P0 for t in stamps]
    delta = [(pressures[t] * P0 - bar * 1e5) for t, (_, bar) in zip(stamps, table, strict=True)]
    dt = max(abs(a-b)*scale for a, b in zip(events, analytic(0, ratio)[1:], strict=True))
    require(max(map(abs, errors)) <= .01 and dt <= 1e-6, "closed solution mismatch")
    return dict(sonic_end_s=events[0]*scale, equalization_s=events[1]*scale,
                analytic_max_pa=max(map(abs, errors)), analytic_event_max_s=dt,
                printed_max_before_last_pa=max(map(abs, delta[:-1])), printed_last_delta_pa=delta[-1])


def readings(raw):
    x0, y0 = raw["origin"]
    ax, ay = raw["across"]
    bx, by = raw["down"]
    det = ax*by - ay*bx
    data = []
    for x, y in raw["centers"]:
        t = 5 * ((x-x0)*by - (y-y0)*bx) / det
        p = 1 - ((y-y0)*ax - (x-x0)*ay) / det
        require((data[-1][0] if data else 0) < t <= 5 and 0 < p <= 1, "invalid markers")
        data.append((t, p))
    require(len(data) == 48, "missing markers")
    return data


def experiment(binary, data, volume, diameter, ratio, thermal):
    dt = (.15, .162)
    dates = [max(0., t+d) for t, _ in data for d in (0., *dt, -dt[0], -dt[1])] + [6.]
    fine, ef = run(binary, volume, diameter, ratio, dates, .0025, thermal)
    dp = de = None
    if thermal == "adiabatic":
        coarse, ec = run(binary, volume, diameter, ratio, dates, .005, thermal)
        dp = max(abs(coarse[t]-fine[t]) for t in dates)
        de = max(abs(a-b) for a, b in zip(ec, ef, strict=True))
        require(dp <= 1e-8 and de <= 1e-7, "refinement mismatch")
    diffs = [fine[t]-p for t, p in data]

    def count(width, height):
        return sum(fine[t+width] - height <= p <= fine[max(0., t-width)] + height for t, p in data)

    return dict(count=len(data), bias=fmean(diffs), mae=fmean(map(abs, diffs)),
                max_abs=max(map(abs, diffs)), compatible=count(dt[0], .0075),
                expanded=count(dt[1], .0115), refinement_pressure=dp, refinement_event=de,
                sonic_end=ef[0], equalization=ef[1], pressures=[round(fine[t], 9) for t, _ in data])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    raw = json.loads((HERE / "points.json").read_text())
    results = {"atkinson": example(binary)}
    for key, args in [("fast", (.00492, .00636, .085)), ("slow", (.0291, .00163, .093))]:
        results[key] = {model: experiment(binary, readings(raw[key]), *args, model)
                        for model in ("adiabatic", "isothermal")}
    print(json.dumps(results, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
