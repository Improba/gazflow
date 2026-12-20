"""Banc séparé de vérification du démarrage de la détente sans paroi."""

from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import numpy as np

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "paroi_reelle"
sys.path.insert(0, str(BASE))
import etude
from etude import eu
import lois
from lois import call, raw, require

TUBE = "e239c83bf0c13f87c0a3e744d10b935f68cd627ecfe49aae2be672c4bcd2bd57"


@contextmanager
def executable():
    """Ajouter deux modes à une copie temporaire du programme de référence."""
    source = (BASE / "tube.cpp").read_bytes()
    require(sha256(source).hexdigest() == TUBE, "version du tube")
    text = source.decode().replace("int main(", '#include "eventail.hpp"\nint main(')
    text = text.replace('if (mode == "tube")', '''
    if (mode == "project") projection(gas);
    else if (mode == "probe") Probe(gas).observe();
    else if (mode == "tube")''')
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "probe"
        cpp = path.with_suffix(".cpp")
        cpp.write_text(text)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", "-Werror",
                        "-O3", "-ffp-contract=off", "-I", str(HERE),
                        str(cpp), "-o", str(path)], check=True)
        yield path


def project(exe, tab, rest, edges, time):
    """Moyennes conservatives des cellules sur le tube entier, avant réflexion."""
    edges = np.asarray(edges)
    require(edges.ndim == 1 and len(edges) >= 2 and edges[0] == 0., "origine des faces")
    args = raw(*rest, time, len(edges)-1, *edges[1:])
    return call(exe, "project", tab, args).reshape(len(edges)-1, 3)


def solve(exe, tab, rest, positions, cells, factor, end=eu.END, widths=32, snapshots=()):
    """Pressions aux sondes et aux étages, bilans et éventuels profils conservatifs."""
    args = raw(cells, factor, eu.L, eu.D, end, eu.CFL, *rest, widths,
               len(positions), *positions, len(snapshots), *snapshots)
    out = call(exe, "probe", tab, args)
    steps, start = map(int, out[:2])
    times = np.linspace(0, end, steps+1)
    ns = len(positions)
    tail = 2 + steps*(ns+2)
    rows = out[2:tail].reshape(steps, ns+2)
    pressure = np.vstack((rows[:, :ns], out[tail:tail+ns]))
    stages = rows[:, ns:]
    cfl, final_exit = out[tail+ns:tail+ns+2]
    first, last, boundary, wall = eu.AREA * out[-12:].reshape(4, 3)
    residual = last - first - boundary - wall
    require(np.all(np.abs(residual) < 1e-10 * np.abs(boundary)), "défaut de bilan")
    fields = etude.fields
    balance = dict(steps=steps, start_step=start, max_cfl=cfl, min_exit_pa=stages.min(),
                   final_exit_pa=final_exit, initial=fields(first), final=fields(last),
                   boundary=fields(boundary), wall=fields(wall), residual=fields(residual))
    result = times, pressure, balance, stages
    profiles = out[tail+ns+2:-12].reshape(len(snapshots), 1+cells*3)
    if len(snapshots):
        return *result, [(times[int(row[0])], row[1:].reshape(cells, 3)) for row in profiles]
    return result
