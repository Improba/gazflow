"""Reconstituer le témoin 20231119 à partir du dépôt officiel GasLibE-39."""
import argparse
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile

ARCHIVE = "af566f4a9a3557dd1d2581e369de548fc030e6543b2402060fa9f5912ff39a45"
MANIFEST = Path(__file__).resolve().parents[1] / "docs/testing/references/gaslib39.sha256"


def historical(name, raw):
    if name.endswith(".net"):
        raw = raw.replace(b"<framework:title>GasLibE_39<", b"<framework:title>GasLib_39<")
        raw = raw.replace(b"<framework:date>2026-08-31<", b"<framework:date>2023-10-28<")
    elif name.endswith(".scn"):
        raw = raw.replace(b'id="GasLibE_39_scenario_', b'id="GasLib_39_scenario_')
        raw = raw.replace(b' unit="1000m_cube_per_hour"', b"")
        if name.endswith("_01.scn"):
            raw += b"\n"
    return name.replace("GasLibE-39", "GasLib-39").replace("20260831", "20231119"), raw


def extract(archive, dest, topology_only=False):
    if sha256(archive.read_bytes()).hexdigest() != ARCHIVE:
        raise ValueError("Empreinte GasLibE-39 différente de la version Zenodo 22141135")
    with ZipFile(archive) as z:
        files = dict(historical(n, z.read(n)) for n in z.namelist())
    manifest = "".join(f"{sha256(raw).hexdigest()}  {name}\n" for name, raw in sorted(files.items()))
    if manifest != MANIFEST.read_text():
        raise ValueError("Écart au témoin GasLib-39 de 2023")
    dest.mkdir(exist_ok=True, parents=True)
    for name, raw in files.items():
        if not topology_only or name.endswith((".cs", ".net")):
            (dest / name).write_bytes(raw)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("dest", type=Path)
    parser.add_argument("--topology-only", action="store_true")
    args = parser.parse_args()
    extract(args.archive, args.dest, args.topology_only)
