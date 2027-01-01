"""Generate the inputs for the 78 campaign. No simulation or fitting."""
import json
from pathlib import Path

HERE = Path(__file__).parent
SEED = 0x78AB2027
FAMILIES = ("tree", "ring", "parallel", "ladder")
LOADS = {
    # tick (1/8 s), signed load multipliers at the two terminals
    "swing": [(0, 0, 0), (4, 0, 0), (16, -1, 0), (32, 1, -1),
              (48, 1, 1), (64, 0, 0), (80, 0, 0)],
    "pulse": [(0, 0, 0), (4, 0, 0), (8, 1, 0), (12, -1, 0),
              (20, 0, 1), (24, 0, -1), (32, 0, 0), (80, 0, 0)],
}


def generate(seed=SEED):
    def draw(n):
        nonlocal seed
        seed = (1664525 * seed + 1013904223) % 2**32
        return seed * n // 2**32

    for family in FAMILIES:
        for index in range(3):
            n = 3 + index
            pairs = [(0, 1)]
            if family == "tree":
                pairs.extend((1 + draw(i - 1), i) for i in range(2, n + 1))
            elif family == "ladder":
                for i in range(1, n):
                    pairs.extend([(i, i + 1), (i + n, i + n + 1)])
                pairs.extend((i, i + n) for i in range(1, n + 1))
                n *= 2
            else:
                pairs.extend((i, i + 1) for i in range(1, n))
                if family == "ring":
                    pairs.append((n, 1))
                else:
                    pairs.extend((i, i + 1) for i in range(1, n))
            pairs.extend([(n, n + 1), (1, n + 2)])
            nodes = [{"id": f"n{i}", "elevation_m": 0,
                      "kind": "entry" if i == 0 else "exit" if i > n else "interior"}
                     for i in range(n + 3)]
            edges = [{"id": f"e{i}", "from": f"n{a}", "to": f"n{b}", "kind": "pipe",
                      "length_m": 200*(1 + draw(3)), "diameter_m": (4 + draw(6))/10,
                      "roughness_m": 0} for i, (a, b) in enumerate(pairs)]
            qa, qb = [(4 + draw(5))/8 for _ in range(2)]
            for load, knots in LOADS.items():
                conditions = [{"time_s": tick/8, "pressure_pa_abs": {"n0": 3e6},
                               "mass_injection_kg_s": {f"n{n+1}": a*qa, f"n{n+2}": b*qb}}
                              for tick, a, b in knots]
                yield {"id": f"{family}-{index}-{load}",
                       "network": {"nodes": nodes, "edges": edges}, "conditions": conditions}


def archive():
    return "".join(json.dumps(case, separators=(",", ":")) + "\n" for case in generate())


if __name__ == "__main__":
    (HERE / "inputs.jsonl").write_text(archive())
