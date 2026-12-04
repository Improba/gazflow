"""Stationary consistency check and figure 6/7 extraction for Hafsi, Ayed & Elaoud (2020)."""
import argparse
import csv
import hashlib
import math
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile



def bisect(func, low, high):
    assert func(low) >= 0 >= func(high)
    for _ in range(64):
        mid = (low + high) / 2
        if func(mid) > 0:
            low = mid
        else:
            high = mid
    return (low + high) / 2


def stationary():
    # Eq. (2), section 4.2, tables 1 and 2. Positive q23 points from 2 to 3.
    d2, d3 = 14.192, 28.384
    q23 = bisect(lambda q: 80*(d3-q)**2 - 90*(d2+q)**2 - 100*q*q, 0, d3)
    flows = d3-q23, d2+q23, q23
    alpha, beta = -190.25e-5 / 100_000, 0.9929
    # SI molar gas constant from exact defining constants N_A and k_B (BIPM SI Brochure).
    gas_r = 6.02214076e23 * 1.380649e-23 / 0.01604
    diam, area, inlet = 0.6, math.pi * 0.6**2 / 4, 5e6
    potential = lambda p: p / (beta + alpha*p)
    def downstream(mass, length):
        loss = 0.001 * gas_r * 278 * length * mass**2 / (2 * diam * area**2)
        def residual(p):
            # Simpson quadrature of integral p/Z(p) dp. Sixteen panels on this smooth interval.
            h = (inlet-p) / 16
            integral = (potential(p) + potential(inlet) + sum(
                (4 if j % 2 else 2)*potential(p+j*h) for j in range(1,16))) * h/3
            return integral - loss
        return bisect(residual, 4e6, inlet) / 100_000
    return flows, (downstream(flows[1], 90e3), downstream(flows[0], 80e3))


def figure_trace(image, axes, legend):
    x0, x24, ylow, yhigh, low_bar, high_bar = axes
    for hour in range(0, 25, 2):
        x = round(x0 + (x24-x0)*hour/24)
        pixels = []
        for i in range(max(x0+1,x-1), min(x24-1,x+1)+1):
            for j in range(yhigh+1, ylow):
                if legend[0] <= i <= legend[1] and legend[2] <= j <= legend[3]:
                    continue
                offset = 3*(j*993+i)
                red, green, blue = image[offset:offset+3]
                if red > 175 and green < 105 and blue < 105:
                    pixels.append(j)
        if pixels:
            yield hour, round(low_bar+(ylow-statistics.median(pixels))*
                              (high_bar-low_bar)/(ylow-yhigh), 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", type=Path)
    args = parser.parse_args()
    digest = hashlib.sha256(args.pdf.read_bytes()).hexdigest()
    if digest != "f8c034ee055ddea630bb1429d8792abd62dff6cf5de1d28cad9a8b0098901022":
        parser.error("PDF differs from the edition used to calibrate the figure axes")
    with tempfile.TemporaryDirectory() as directory:
        prefix = str(Path(directory)/"figures")
        subprocess.run(["pdftoppm","-f","10","-l","10","-r","120","-singlefile",
                        str(args.pdf),prefix], check=True)
        with open(prefix+".ppm", "rb") as raw:
            if [raw.readline().strip() for _ in range(3)] != [b"P6", b"993 1404", b"255"]:
                raise ValueError("unexpected Poppler raster dimensions or RGB encoding")
            image = raw.read()
            if len(image) != 993*1404*3:
                raise ValueError("incomplete raster")
            n2 = dict(figure_trace(image,(342,686,479,239,47.5,50.),(531,685,242,305)))
            n3 = dict(figure_trace(image,(348,693,796,565,47.5,50.5),(530,691,565,635)))
    flow, pressure = stationary()
    print("steady pipe flow [kg/s]",flow,"node 2/3 pressure [bar]",pressure,file=sys.stderr)
    out = csv.writer(sys.stdout,lineterminator="\n")
    out.writerow(["time_h","node2_bar","node3_bar"])
    for hour in sorted(n2.keys() | n3.keys()):
        out.writerow([hour,n2.get(hour,""),n3.get(hour,"")])


if __name__ == "__main__":
    main()
