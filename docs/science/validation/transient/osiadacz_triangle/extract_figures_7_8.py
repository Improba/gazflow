"""Read selected plotted flows from Pambour et al., figures 7a and 8a."""

import argparse
import csv
import sys

import fitz

from extract_figure_6 import calibrated_series


def select_flow_curves(drawings, *, left, top, bottom, colors):
    selected = {}
    for path in drawings:
        rect = path["rect"]
        if not (left[0] <= rect.x0 <= left[1] and top <= rect.y0 <= rect.y1 <= bottom
                and rect.width > 145 and len(path["items"]) == 48):
            continue
        label = colors.get(path["color"])
        if label is None:
            continue
        source = "pambour" if path["dashes"] == "[] 0" else "simone"
        key = source, label
        if key in selected:
            raise ValueError(f"duplicate plotted flow series {key}")
        selected[key] = path
    expected = {(source, label) for source in ("pambour", "simone") for label in colors.values()}
    if set(selected) != expected:
        raise ValueError("could not identify exactly the plotted Pambour and SIMONE flows")
    return selected


def extract_flows(document):
    pipes_page = document[13].get_drawings()
    entry_page = document[14].get_drawings()
    pipes = select_flow_curves(pipes_page, left=(110, 111), top=309, bottom=459,
                               colors={(0, 0, 0): "pipe_1", (1, 0, 0): "pipe_2", (0, 0, 1): "pipe_3"})
    entry = select_flow_curves(entry_page, left=(120, 121), top=85, bottom=236,
                               colors={(0, 0, 0): "entry_1"})
    return {
        **{key: calibrated_series(pipes_page, path, plot_bottom=459, upper_value=60, lower_value=0,
                                  time_uncertainty_s=2)
           for key, path in pipes.items()},
        **{key: calibrated_series(entry_page, path, plot_bottom=236, upper_value=90, lower_value=30)
           for key, path in entry.items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", help="University of Groningen PDF of Pambour et al., DOI 10.1016/j.jngse.2015.11.036")
    args = parser.parse_args()
    with fitz.open(args.pdf) as document:
        readings = extract_flows(document)
    columns = [(source, label) for source in ("pambour", "simone")
               for label in ("pipe_1", "pipe_2", "pipe_3", "entry_1")]
    output = csv.writer(sys.stdout, lineterminator="\n")
    output.writerow(["time_s", *(f"{source}_{label}_sm3_s" for source, label in columns)])
    for index in range(0, 49, 4):
        output.writerow([index * 1800, *(f"{readings[column][index]:.1f}" for column in columns)])


if __name__ == "__main__":
    main()
