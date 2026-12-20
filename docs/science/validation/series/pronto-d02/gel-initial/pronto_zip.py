"""Extrait un membre PRONTO après contrôle de l'index ZIP et de son CRC."""

import argparse
import struct
import zipfile
import zlib
from pathlib import Path

CENTRAL_START = 1720480438
PREFIX = "PRONTO benchmark case study/C0 Normal and Slugging conditions/"
MEMBERS = {
    "developpement": PREFIX + "Test10/Process Data/0912Testday4.csv",
    "reserve": PREFIX + "Test11/Process Data/0626Testday5.csv",
}


def contents(index, member, raw):
    with zipfile.ZipFile(index) as archive:
        entry = archive.getinfo(member)
    magic, _, flags, method, _, _, _, _, _, name_len, extra_len = struct.unpack_from("<4s5H3I2H", raw)
    payload = 30 + name_len + extra_len
    if (magic != b"PK\x03\x04" or method != 8 or flags & 1
            or raw[30:30 + name_len].decode("ascii") != entry.filename):
        raise ValueError("En-tête local ZIP incompatible")
    start = raw[payload:payload + entry.compress_size]
    result = zlib.decompress(start, -15)
    if len(result) != entry.file_size or zlib.crc32(result) != entry.CRC:
        raise ValueError("CRC ou taille du membre incompatible")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=MEMBERS)
    args = parser.parse_args()
    name = args.phase
    raw = Path(f"{name}.zip-part").read_bytes()
    result = contents("pronto-catalogue.tail", MEMBERS[name], raw)
    with Path(f"{name}.csv").open("xb") as output:
        output.write(result)


if __name__ == "__main__":
    main()
