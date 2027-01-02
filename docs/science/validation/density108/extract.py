"""Reproduce the numeric subset of Owuna et al. (2024). See protocol.md for attribution."""

import hashlib
from pathlib import Path
import re
import subprocess
import sys


def extract(path: Path) -> None:
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest != "6f38dbda672faae5bbd15dd3c0d2419bf4e0ff3e7dacc43f6ac380401345b425":
        raise ValueError(f"Unexpected source PDF: {digest}")
    text = subprocess.check_output(["pdftotext", "-layout", path, "-"], encoding="utf-8")
    print("table,row,x_h2,temperature_k,pressure_mpa_abs,density_kg_m3,uc_kg_m3")
    for table, fraction, count in [(10, "0.0532", 80), (11, "0.0858", 91), (12, "0.2031", 134)]:
        block = text.split(f"Table {table}\nExperimental density", 1)[1]
        block = block.split("Relative deviation (Dev. (%)", 1)[0]
        if f"{fraction} H2" not in block or f"Table {table} (continued" not in block:
            raise ValueError(f"Unexpected heading in Table {table}")
        lines = re.findall(r"^ *\d{3}\.\d\d +.*$", block, re.M)
        if len(lines) != count:
            raise ValueError(f"Expected {count} points in Table {table}")
        x = float(fraction)
        mass_g_mol = 16.04246 * (1 - x) + 2.01588 * x
        for row, line in enumerate(lines, 1):
            fields = line.replace("− ", "-").split()
            # Equation 6 uses amount density. Check the pressure basis without a GERG call.
            t, p, rho, u, _, _, z, _, _ = map(float, fields)
            p_mpa = z * rho * 8.3144626 * t / (1000 * mass_g_mol)
            if not (abs(p - p_mpa) <= 0.02 and u > 0):
                raise ValueError(f"Check Table {table}, row {row}")
            print(table, row, fraction, *fields[:4], sep=",")


if __name__ == "__main__":
    extract(Path(sys.argv[1]))
