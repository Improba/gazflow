"""Verify the Princeton Superpipe profiles and separate inputs from pressure data."""

import argparse
import hashlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / "files.sha256"


def tables(folder):
    inputs = ["id diameter_m mean_m_s density_kg_m3 viscosity_pa_s"]
    observations = ["id loss_pa_m"]
    for entry in MANIFEST.read_text(encoding="ascii").splitlines():
        digest, name = entry.split()
        data = (folder / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"{name}: source fingerprint mismatch")
        rows = data.decode("ascii").splitlines()

        def value(index, label):
            title, number = rows[index].rsplit(maxsplit=1)
            if title.rstrip(".") != label:
                raise ValueError(f"{name}: expected {label} at line {index+1}")
            return number

        profile = value(0, "Reynolds number")
        diameter = value(13, "Diameter (m)")
        speed = value(3, "Average velocity (m/s)")
        density = value(10, "Density (kg/m3)")
        viscosity = value(12, "Viscosity (N-sec/m2)")
        gradient = value(6, "Pressure drop (Pa/m)")
        if profile + ".txt" != name or not float(gradient) < 0:
            raise ValueError(f"{name}: wrong profile or gradient sign")
        inputs.append(f"{profile} {diameter} {speed} {density} {viscosity}")
        observations.append(f"{profile} {gradient.removeprefix('-')}")
    return tuple(("\n".join(lines) + "\n").encode("ascii") for lines in (inputs, observations))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profiles", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(exist_ok=True, parents=True)
    for name, data in zip(("inputs.txt", "observations.txt"), tables(args.profiles), strict=True):
        (args.output / name).write_bytes(data)
        print(hashlib.sha256(data).hexdigest(), name)
