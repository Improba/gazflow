"""Extract the two published Osiadacz pressure paths from Pambour et al., Fig. 6."""

import argparse
import csv
import math
import sys

import fitz


def plotted_paths(page):
    drawings = page.get_drawings()
    profiles = sorted(
        (
            path for path in drawings
            if path["color"] == (1, 0, 0)
            and path["dashes"] != "[] 0"
            and path["rect"].width > 140
            and path["rect"].y1 < 190
        ),
        key=lambda path: path["rect"].x0,
    )
    if len(profiles) != 2:
        raise ValueError("expected two red dotted profiles in Figure 6")
    return drawings, profiles


def calibrated_series(drawings, profile, *, plot_bottom, upper_value, lower_value, time_uncertainty_s=1):
    bounds = profile["rect"]
    grid = sorted(
        rect.y0
        for path in drawings
        if path["color"] == (0.875, 0.875, 0.875)
        and (rect := path["rect"]).height == 0
        and math.isclose(rect.x0, bounds.x0, abs_tol=0.01)
        and math.isclose(rect.x1, bounds.x1, abs_tol=0.01)
        and rect.y0 <= plot_bottom
    )
    if len(grid) != 7 or any(
        not math.isclose(y, grid[0] + index * (grid[-1] - grid[0]) / 6, abs_tol=0.01)
        for index, y in enumerate(grid)
    ):
        raise ValueError("expected seven equally spaced ordinate grid lines")
    segments = profile["items"]
    if (
        len(segments) != 48
        or any(segment[0] != "c" for segment in segments)
        or any(left[-1] != right[1] for left, right in zip(segments, segments[1:]))
    ):
        raise ValueError("expected a continuous 48-segment plotted pressure path")
    values = []
    points = [segments[0][1], *(segment[-1] for segment in segments)]
    for index, point in enumerate(points):
        seconds = 86400 * (point.x - bounds.x0) / bounds.width
        if not math.isclose(seconds, index * 1800, abs_tol=time_uncertainty_s):
            raise ValueError(f"plotted time exceeds {time_uncertainty_s} s from the half-hour grid")
        value = upper_value - (upper_value - lower_value) * (point.y - grid[0]) / (grid[-1] - grid[0])
        values.append(value)
    return values


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", help="University of Groningen PDF of Pambour et al., DOI 10.1016/j.jngse.2015.11.036")
    args = parser.parse_args()
    with fitz.open(args.pdf) as document:
        drawings, profiles = plotted_paths(document[13])
    output = csv.writer(sys.stdout, lineterminator="\n")
    output.writerow(("time_s", "node_2_pressure_bar", "node_3_pressure_bar"))
    readings = [
        calibrated_series(drawings, profile, plot_bottom=240, upper_value=50, lower_value=47)
        for profile in profiles
    ]
    for index, (node_2, node_3) in enumerate(zip(*readings)):
        output.writerow((index * 1800, f"{node_2:.2f}", f"{node_3:.2f}"))


if __name__ == "__main__":
    main()
