"""Causal Yamal D02 estimator. Reads only current and past noisy channels, SI units."""
import json
from math import isfinite, pi, sqrt
from sys import stdin, stdout

CHANNELS = ("p0", "p40", "p81", "p121", "q0", "q81", "q121")
TARGETS = ("p20", "q20", "p60", "q60", "p101", "q101")
L, D, C2 = 122000, 1.422, 285.11 * 8.314 / (0.02896 * 0.6)
A = pi * D**2 / 4
K = 0.03 * C2 * L / (D * A**2)
DT = 1440
SIGMA = {"p": 2000, "q": 0.2}
FLOOR = {"p": 2500, "q": 0.75}
# Centre and scale of the pressure coordinate for the normal equations.
SCALE = 10000
ZERO = [0.] * 5


def dot(a, b):
    return sum(x * y for x, y in zip(a, b, strict=True))


def bernstein(x):
    return [0., (1-x)**3, 3*x*(1-x)**2, 3*x*x*(1-x), x**3]


def kernel(x):
    # Four-point Gauss-Legendre on [0,x]. Exact for the degree-six product.
    points = []
    for sign in (-1, 1):
        a = sqrt((3 + sign * 2 * sqrt(6/5)) / 7)
        w = (18 - sign * sqrt(30)) / 36
        for side in (-1, 1):
            points.append((x*w/2, bernstein(x*(1 + side*a)/2)))
    return [[K*sum(w*v[i]*v[j] for w, v in points) for j in range(5)] for i in range(5)]


def flow(state, x):
    row = bernstein(x)
    return dot(state, row), row


def pressure(state, x):
    # p² = p_in² - stateᵀ M state. Evaluate M only at predetermined coordinates.
    gradient = [dot(row, state) for row in MATRICES[x]]
    p0 = state[0] * SCALE
    if p0 <= 0 or min(state[1:]) <= 0:
        raise ValueError("outside positive-flow model")
    p2 = p0*p0 - dot(state, gradient)
    if not p2 > 0:
        raise ValueError("nonpositive squared pressure")
    p = sqrt(p2)
    gradient[0] = -p0 * SCALE
    return p, [-v/p for v in gradient]


def measure(state, key):
    return (pressure if key[0] == "p" else flow)(state, int(key[1:])/121)


MATRICES = {x: kernel(x) for x in [int(k[1:])/121 for k in CHANNELS + TARGETS]
            + [i/6 for i in range(7)]}


def inverse(matrix):
    """Gauss-Jordan with partial pivoting, no fictitious prior on a missing mode."""
    n = len(matrix)
    rows = [r + [float(i == j) for j in range(n)] for i, r in enumerate(matrix)]
    threshold = 1e-12 * max(abs(x) for r in matrix for x in r)
    for i in range(n):
        k = max(range(i, n), key=lambda k: abs(rows[k][i]))
        if abs(rows[k][i]) <= threshold:
            raise ValueError("rank loss")
        rows[i], rows[k] = rows[k], rows[i]
        unit = [v / rows[i][i] for v in rows[i]]
        rows[i] = unit
        for j in range(n):
            if i != j:
                rows[j] = [v - rows[j][i]*u for v, u in zip(rows[j], unit, strict=True)]
    return [r[n:] for r in rows]


def balance(state, i, sign):
    # Pressure equivalent of the mass change plus trapezoidal net discharge.
    value, row = 0., ZERO.copy()
    for f, x, weight in (
        (pressure, i/3, sign/6), (pressure, (2*i+1)/6, 4*sign/6),
        (pressure, (i+1)/3, sign/6), (flow, i/3, -DT*3*C2/(2*A*L)),
        (flow, (i+1)/3, DT*3*C2/(2*A*L)),
    ):
        v, grad = f(state, x)
        value += weight*v
        row = [a + weight*b for a, b in zip(row, grad, strict=True)]
    return value, row


def equations(states, readings):
    for i, data in enumerate(readings):
        for key in CHANNELS:
            if key in data:
                value, row = measure(states[i], key)
                yield data[key] - value, ZERO*i + row + ZERO*(len(states)-1-i), SIGMA[key[0]]
    if len(states) == 2:
        for i in range(3):
            old, a = balance(states[0], i, -1)
            new, b = balance(states[1], i, 1)
            yield -(old + new), a + b, 30000


def fit(states, readings):
    n = 5 * len(states)
    for _ in range(20):
        rows = list(equations(states, readings))
        normal = [[sum(a[i]*a[j]/s**2 for _, a, s in rows) for j in range(n)]
                  for i in range(n)]
        rhs = [sum(a[i]*v/s**2 for v, a, s in rows) for i in range(n)]
        covariance = inverse(normal)
        delta = [dot(r, rhs) for r in covariance]
        if max(map(abs, delta)) < 1e-7:
            return states[-1], [r[-5:] for r in covariance[-5:]]
        states = [[v + delta[i*5+j] for j, v in enumerate(x)] for i, x in enumerate(states)]
    raise ValueError("Gauss-Newton did not converge")


def variance(row, covariance):
    v = dot([dot(r, row) for r in covariance], row)
    if not isfinite(v) or v < 0:
        raise ValueError("invalid uncertainty")
    return v


def screen(data):
    q = (data["q0"] + data["q121"]) / 2
    seed = [data["p0"]/SCALE] + [q]*4
    scores = {}
    for key in CHANNELS[:4]:
        state, cov = fit([seed], [{k: v for k, v in data.items() if k != key}])
        value, row = measure(state, key)
        scores[key] = (data[key] - value) / sqrt(SIGMA["p"]**2 + variance(row, cov))
    worst = max(scores, key=lambda k: abs(scores[k]))
    alarm = worst if abs(scores[worst]) > 8 else None
    clean = {k: v for k, v in data.items() if k != alarm}
    return alarm, scores, clean, fit([seed], [clean])


def predict(solution, age):
    state, cov = solution
    report = {}
    for key in TARGETS:
        value, row = measure(state, key)
        radius = 1.96 * sqrt(variance(row, cov) + FLOOR[key[0]]**2)
        report[key] = [value, radius]
    return dict(targets=report, pressure_age_s=age, uncertain=True)


def run(samples):
    previous = None
    for i, sample in enumerate(samples):
        data = sample["readings"]
        if (set(sample) != {"time_s", "readings"} or sample["time_s"] != DT*(i+1)
                or not data.keys() <= set(CHANNELS)
                or any(type(v) not in (int, float) or not isfinite(v) or v <= 0
                       for v in data.values())):
            raise ValueError("invalid sensor packet")
        out = dict(time_s=sample["time_s"], alarm=None, scores={}, snapshot=None, window=None)
        if set(data) == set(CHANNELS):
            alarm, scores, clean, result = screen(data)
            out.update(alarm=alarm, scores=scores, snapshot=predict(result, 0))
            joint = result if previous is None else fit(
                [previous[0], result[0]], [previous[1], clean])
            out["window"] = predict(joint, 0)
            previous = result[0], clean
        else:
            if set(data) == set(CHANNELS[4:]) and previous is not None:
                joint = fit([previous[0]]*2, [previous[1], data])
                out["window"] = predict(joint, DT)
            out["reason"] = "no_pressure" if not any(k.startswith("p") for k in data) else "incomplete"
            previous = None
        yield out


if __name__ == "__main__":
    for packet in run(map(json.loads, stdin)):
        print(json.dumps(packet, allow_nan=False, sort_keys=True), file=stdout, flush=True)
