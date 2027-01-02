"""Score all Superpipe pressure-loss predictions against the frozen measurements."""

import argparse
import hashlib
import math
from pathlib import Path
from statistics import fmean

INPUTS = "e6796ac4de5a9b107d066146b225c8d74c8f91efb3d51307819af9c99035d3d3"
OBSERVATIONS = "958a7ec2482570747a56073fab6c6c0c3748bef7f219dc8bbf10b5e6711b1489"
MODEL_NAMES = ("Colebrook-White", "Hofer")


def frozen(path, expected):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"{path.name}: fingerprint mismatch")
    return [line.split() for line in data.decode("ascii").splitlines()[1:]]


def scalar_losses(diameter, speed, density, viscosity):
    """Independent smooth-pipe calculation using the velocity form of Re."""
    re = speed * diameter * density / viscosity
    lo, hi = 1.0, 100.0
    for _ in range(60):
        x = (lo + hi) / 2
        if x + 2 * math.log10(2.51 * x / re) > 0:
            hi = x
        else:
            lo = x
    hofer = -2 * math.log10(4.518 * math.log10(re / 7) / re)
    scale = density * speed**2 / (2 * diameter)
    return scale / x**2, scale / hofer**2


def profiles(folder):
    inputs = frozen(folder / "inputs.txt", INPUTS)
    observations = frozen(folder / "observations.txt", OBSERVATIONS)
    rows = (folder / "predictions.txt").read_text(encoding="ascii").splitlines()
    if len(rows) != 79 or rows[0] != "id speed_percent colebrook_pa_m hofer_pa_m":
        raise ValueError("Expected 78 predictions and their header")
    predictions = iter(rows[1:])
    for source, (profile, loss) in zip(inputs, observations, strict=True):
        if source[0] != profile:
            raise ValueError("Mismatched profile")
        diameter, speed, density, viscosity = map(float, source[1:])
        series = []
        for percent in (99, 100, 101):
            identifier, factor, cw, hofer = next(predictions).split()
            if (identifier, factor) != (profile, str(percent)):
                raise ValueError(f"Expected {profile} at {percent}%")
            pair = float(cw), float(hofer)
            expected = scalar_losses(diameter, speed * percent / 100, density, viscosity)
            for name, actual, reference in zip(MODEL_NAMES, pair, expected, strict=True):
                if not math.isclose(actual, reference, rel_tol=1e-11):
                    raise ValueError(f"{profile} at {percent}%: invalid {name} prediction")
            series.append(pair)
        yield profile, float(loss), series


def summary(group):
    spread = [abs(series[1][0] - series[1][1]) for _, _, series in group]
    smaller = sum(delta < abs(series[1][0] - loss)
                  for delta, (_, loss, series) in zip(spread, group, strict=True))
    print(f"Spread smaller than Colebrook error in {smaller}/{len(group)}, "
          f"strict majority {smaller * 2 > len(group)}, maximum spread {max(spread):.6g} Pa/m")
    for j, name in enumerate(MODEL_NAMES):
        errors = [nominal[j] - loss for _, loss, (_, nominal, _) in group]
        relative = [100 * abs(error) / loss
                    for error, (_, loss, _) in zip(errors, group, strict=True)]
        above = sum(min(lo[j], hi[j]) > loss for _, loss, (lo, _, hi) in group)
        below = sum(max(lo[j], hi[j]) < loss for _, loss, (lo, _, hi) in group)
        peak = max(range(len(group)), key=lambda i: abs(errors[i]))
        peak_pct = relative.index(max(relative))
        print(f"{name}: bias {fmean(errors):+.6g} Pa/m, "
              f"largest signed departure {errors[peak]:+.6g} Pa/m at {group[peak][0]}, "
              f"mean absolute {fmean(relative):.5f}%, "
              f"max {relative[peak_pct]:.5f}% at {group[peak_pct][0]}, "
              f"above {above}, below {below}, bracketed {len(group)-above-below}")


def report(folder, details):
    cases = list(profiles(folder))
    if details:
        print("id observed_pa_m colebrook_pa_m hofer_pa_m colebrook_error_pa_m hofer_error_pa_m")
        for profile, loss, (_, nominal, _) in cases:
            print(profile, loss, *nominal, *(predicted - loss for predicted in nominal))
    for high in (False, True):
        group = [case for case in cases if (float(case[0]) > 3e6) == high]
        print("Re > 3 million" if high else "Re <= 3 million")
        summary(group)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--details", action="store_true")
    args = parser.parse_args()
    report(args.folder, args.details)
