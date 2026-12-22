"""Construit la table HEOS et la table de transport de thermique40."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "detente" / "thermique40"))
import thermique as th


def tables():
    th.require(th.cp.__version__ == "8.1.0", "version de CoolProp")
    gas = th.cp.AbstractState("HEOS", "Nitrogen")
    r = th.np.linspace(*th.LIMITS[:2], th.FINE + 1)
    e = th.np.linspace(*th.LIMITS[2:], 2 * th.FINE + 1)
    props = th.np.array([th.props(gas, rho, u) for rho in r for u in e])
    return (th.raw(*th.initial("HEOS", 5130000.)) + th.table("HEOS", th.FINE)
            + props.tobytes())


if __name__ == "__main__":
    sys.stdout.buffer.write(tables())
