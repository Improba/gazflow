"""Generate the reserved equal-delay networks without GazFlow or a solver."""

import json
from itertools import accumulate


def cases():
    seed = 0x97A12027

    def draw(n):
        nonlocal seed
        seed = (1664525 * seed + 1013904223) % 2**32
        return (seed * n) >> 32

    for index, (name, rows, columns, diameter, sign) in enumerate([
        ("fork", (3/5, 4/5), (1,), 0.5, 1),
        ("fan", (2/7, 3/7, 6/7), (1,), 0.75, -1),
        ("braid", (3/5, 4/5), (5/13, 12/13), 1.125, 1),
    ]):
        spans = [7 + 2 * (index + draw(4)) for _ in range(5)]
        cuts = list(accumulate(spans, initial=0))
        peak = sign * (8 + draw(9)) / 8
        times = [0, 4, 17 + draw(5), 28, 37 + draw(7), 52, 60, 64, 128]
        loads = [0, peak, peak, 0, -peak, -peak, 0, peak/2, 0]
        if name == "fan":
            times[1:4] = [8, 10, 12]
        # The spike on the fan contrasts with two longer signed ramps.
        knots = [[t / 16, d] for t, d in zip(times, loads, strict=True)]
        for kind in ("single", "serial", "network"):
            x = {"s": 0, "t": cuts[-1]}
            edges = []

            def pipe(a, b, ratio=1):
                edges.append(dict(id=f"p{len(edges)}", kind="pipe",
                                  length_m=12.5 * (x[b] - x[a]),
                                  diameter_m=diameter * ratio, roughness_m=0,
                                  **{"from": a, "to": b}))

            if kind == "single":
                pipe("s", "t")
            elif kind == "serial":
                ports = ["s", "a", "b", "c", "d", "t"]
                x = dict(zip(ports, cuts, strict=True))
                for a, b in zip(ports, ports[1:]):
                    pipe(a, b)
            else:
                x.update(a=cuts[1], d=cuts[4])
                pipe("s", "a")
                for i, u in enumerate(rows):
                    x[f"b{i}"] = cuts[2]
                    pipe("a", f"b{i}", u)
                for j, v in enumerate(columns):
                    x[f"c{j}"] = cuts[3]
                    for i, u in enumerate(rows):
                        pipe(f"b{i}", f"c{j}", u * v)
                    pipe(f"c{j}", "d", v)
                pipe("d", "t")
            nodes = [dict(id=node, elevation_m=0,
                          kind={"s": "entry", "t": "exit"}.get(node, "interior"))
                     for node in x]
            yield dict(id=f"{name}-{kind}", cuts=cuts, x=x, knots=knots,
                       network=dict(nodes=nodes, edges=edges))


def manifest():
    return "".join(json.dumps(case, separators=(",", ":")) + "\n" for case in cases())


if __name__ == "__main__":
    print(manifest(), end="")
