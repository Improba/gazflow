"""Summarize Jiaqi He's measured pressures and GPN-DT residuals offline."""

import argparse
import csv
import hashlib
import io
import math
from pathlib import Path
from statistics import fmean
from zipfile import ZipFile


SHA256 = "d98e433fd764c9841f00f9ed412d6da5f92325aad0503a95c17173faf91a4184"
CHANNELS = ("i", "o1", "o2", "o3", "o4")


def columns(archive, name, prefix):
    with archive.open(name) as stream:
        reader = csv.reader(io.TextIOWrapper(stream, encoding="utf-8", newline=""))
        if next(reader) != [prefix + c for c in CHANNELS]:
            raise ValueError(f"{name}: unexpected channel order")
        rows = [list(map(float, row)) for row in reader]
    if len(rows) != 1000 or any(
        len(row) != len(CHANNELS) or not all(map(math.isfinite, row)) for row in rows
    ):
        raise ValueError(f"{name}: expected 1000 complete rows")
    return zip(*rows, strict=True)


def report(path):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != SHA256:
        raise ValueError("Unexpected PressureData.zip SHA-256")
    with ZipFile(io.BytesIO(data)) as archive:
        actual = columns(archive, "actual_pressure.csv", "Pa")
        virtual = columns(archive, "virtual_pressure.csv", "Pv")
    for channel, values, model in zip(CHANNELS, actual, virtual, strict=True):
        # Same row index only. The CSV files contain no clock or sample identifier.
        errors = [v - a for v, a in zip(model, values, strict=True)]
        span = max(values) - min(values)
        peak = max(map(abs, errors))
        print(f"| Pa{channel} | {span:.3f} | {fmean(errors):+.3f} | "
              f"{fmean(map(abs, errors)):.3f} | {peak:.3f} | {100 * peak / span:.1f} |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="Local copy of PressureData.zip")
    report(parser.parse_args().archive)
