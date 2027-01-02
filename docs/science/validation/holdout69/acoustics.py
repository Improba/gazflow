"""An independent reference for linear, lossless isothermal acoustics.

Only the delay history required by each pipe is retained. The input describes
a graph and oriented ports explicitly. Names never encode the topology.
"""
from collections import defaultdict, deque
from math import fsum, isfinite, pi


def positive(x):
    return type(x) in (float, int) and isfinite(x) and x > 0


def solve(pipes, fixed, injections, *, hz, c, p0):
    """Yield (nodal pressure perturbations, oriented port flows, total kg).

    Pipes are (name, start, end, length, diameter) in SI units. At least one
    pressure port is held at p0. Nodal injections are piecewise linear
    between samples, positive into the network and initially zero.
    """
    if not (positive(c) and positive(p0) and positive(hz) and fixed):
        raise ValueError("invalid wave speed, rest pressure, sampling or boundary")
    ports, history, y = defaultdict(list), {}, {}
    mass = 0.
    for pipe, a, b, length, diameter in pipes:
        if pipe in y or a == b or not positive(length) or not positive(diameter):
            raise ValueError("invalid pipe")
        delay = length*hz/c
        if not delay.is_integer() or delay < 1:
            raise ValueError("off-grid delay")
        y[pipe] = pi*diameter*diameter/(4*c)
        mass += y[pipe]*length*p0/c
        for node, other, sign in ((a, b, 1), (b, a, -1)):
            ports[node].append((pipe, other, sign))
            history[node, pipe] = deque(maxlen=int(delay))
    if not set(fixed) <= ports.keys():
        raise ValueError("unknown pressure port")
    previous = 0.
    for i, loads in enumerate(injections):
        if (not loads.keys() <= ports.keys() or loads.keys() & set(fixed)
                or any(type(q) not in (int, float) or not isfinite(q)
                       or (i == 0 and q != 0) for q in loads.values())):
            raise ValueError("unknown, overdetermined or invalid node load")
        pressure, flows, outgoing = {}, {}, {}
        # Fix the summation algorithm across Python versions. The built-in
        # floating-point sum changed between the 3.11 and 3.12 runtimes.
        total = fsum(loads.values())
        for node, edges in ports.items():
            incoming = {}
            for e, other, _ in edges:
                queue = history[other, e]
                incoming[e] = queue[0] if len(queue) == queue.maxlen else 0.
            p = 0.
            if node not in fixed:
                reflected = fsum(2*y[e]*w for e, w in incoming.items())
                p = (loads.get(node, 0.) + reflected) / fsum(y[e] for e in incoming)
            pressure[node] = p
            for e, _, sign in edges:
                outgoing[node, e] = p - incoming[e]
                outward = y[e]*(p - 2*incoming[e])
                flows[e, node] = sign*outward
                if node in fixed:
                    total += outward
        # Commit all ports together. A one-tick delay must not depend on node order.
        for key, wave in outgoing.items():
            history[key].append(wave)
        mass += (previous + total)/(2*hz)
        previous = total
        yield pressure, flows, mass
