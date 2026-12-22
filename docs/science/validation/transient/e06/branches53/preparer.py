"""Construire sur la sortie standard le banc thermique à débit local."""
import hashlib
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "branches50"
SOURCE = "aac7094edef2695f7b163a54e69e0eea61ef303ff5efb564ad7f1650c1c39451"
DIAGNOSTICS = [f"{part}_{field}" for part in ("tronc", "bras")
               for field in ("Re_max", "h_max_W_m2K", "Qabs_lam_J", "Qabs_interp_J",
                             "Qabs_extrap_J", "Qabs_turb_J")]


def prepare(path):
    raw = Path(path).read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE:
        raise ValueError("version du banc de référence inconnue")
    source = raw.decode("utf-8")
    # Une seule campagne sans argument. Garder la boucle et le schéma initiaux.
    start = source.index("int main(")
    end = source.index("    std::cout << std::setprecision", start)
    source = source[:start] + "int main() {\n    check_coefficient();\n" + source[end:]
    for old, new, count in (
        ("struct Pipe {", (HERE / "convection.inc").read_text() + "\nstruct Pipe {\n"
         "    Exchange exchange;", 1),
        (", double h) {", ") {", 2),
        (", cfl, h);", ", cfl);", 2),
        (", y, h);", ", y);", 4),
        ("if (h > 0) {", "{", 1),
        ("double gain =", """double re = std::abs(x.q) * D / mu_air;
                double h = coefficient(re, gap >= 0);
                double gain =""", 1),
        ("x.e += gain;", """if (!(x.rho > 0 && x.pressure() > 0 && std::isfinite(gain)
                      && std::abs(gain) <= std::abs(gap) && gain * gap >= 0))
                    throw std::runtime_error("échange thermique non physique");
                exchange.record(re, h, gain * (area*dx));
                x.e += gain;""", 1),
        ("double heat = main.heat;", "double heat = main.heat;\n    Exchange lateral;", 1),
        ("heat += arm.heat;", "heat += arm.heat;\n        lateral.merge(arm.exchange);", 1),
        ("if (h > 0) std::cout << ',' << h << ',' << heat;",
         """std::cout << ',' << heat << ',' << main.heat;
    main.exchange.print();
    lateral.print();""", 1),
        ('if (h > 0) std::cout << ",h_W_m2K,chaleur_J";',
         'std::cout << ",chaleur_J,tronc_J,' + ",".join(DIAGNOSTICS) + '";', 1),
    ):
        if source.count(old) != count:
            raise ValueError(f"substitution ambiguë pour {old}")
        source = source.replace(old, new)
    return source


if __name__ == "__main__":
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else BASE
    sys.stdout.write(prepare(folder / "banc.cpp"))
