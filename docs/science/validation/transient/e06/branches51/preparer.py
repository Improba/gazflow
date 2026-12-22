"""Produire sur la sortie standard le banc adiabatique avec contraction 0,62."""
import hashlib
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
BASE = Path(sys.argv[1]) if __name__ == "__main__" and len(sys.argv) == 2 else HERE.parent / "branches50"
SOURCE = "aac7094edef2695f7b163a54e69e0eea61ef303ff5efb564ad7f1650c1c39451"
CC = 0.62


def prepare(path):
    raw = Path(path).read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE:
        raise ValueError("version du banc de référence inconnue")
    source = raw.decode("utf-8")
    # Une seule modification physique. La colonne Cc identifie chaque ligne.
    for old, new in (
        ("double ratio = 0.8 *", f"constexpr double cc = {CC};\n    double ratio = cc *"),
        ("std::cout << nominal", "std::cout << cc << ',' << nominal"),
        ('"N,Y_m,n,t_s,', '"Cc,N,Y_m,n,t_s,'),
    ):
        if source.count(old) != 1:
            raise ValueError("substitution ambiguë")
        source = source.replace(old, new)
    return source


if __name__ == "__main__":
    sys.stdout.write(prepare(BASE / "banc.cpp"))
