"""One causal physical observer. Only noisy visible packets on stdin."""
import json
from math import isfinite, sqrt
from sys import stdin

import estimate as e

# Nodes at every second public coordinate. Bridge the odd number of intervals
# with one longer cell between the two middle instrumented sections.
GRID = tuple(range(0, 61, 2)) + tuple(range(63, 122, 2))
DX = [(b-a)*e.L/121 for a, b in zip(GRID, GRID[1:])]
VOL = [(l+r)*e.A/(2*e.C2) for l, r in zip([0.]+DX, DX+[0.])]
STEP = 5
N = e.DT // STEP
DRAG = .03*e.C2/(e.D*e.A)
KEYS = e.CHANNELS + e.TARGETS
BASIS = [((k+.5)/N) for k in range(N)]


def initial(state):
    p, q = [], []
    for i in GRID:
        x = i/121
        v = [e.dot(row, state) for row in e.kernel(x)]
        p.append(sqrt((e.SCALE*state[0])**2-e.dot(state, v)))
    for l, r in zip(GRID, GRID[1:]):
        q.append(e.flow(state, (l+r)/242)[0])
    model = {k:e.measure(state, k)[0] for k in KEYS}
    return p, q, model


def mass(p):
    return e.dot(p, VOL)


def advance_flow(p, q):
    # At t_i, pressures are known. The two half-step flows straddle t_i.
    # Solve y + a*y² = rhs exactly on the positive branch.
    updated = []
    for j, v in enumerate(q):
        a = .5*STEP*DRAG/(p[j]+p[j+1])
        rhs = v*(1-a*v) + STEP*e.A*(p[j]-p[j+1])/DX[j]
        if rhs <= 0 or not isfinite(rhs):
            raise ValueError("outside positive-flow model")
        updated.append(2*rhs/(1+sqrt(1+4*a*rhs)))
    return updated


def propagate(start, inlet, outlet, shape):
    p, q, previous = start
    p0, qn = p[0], previous["q121"]
    slope = (inlet-p0)/e.DT
    net = 0.
    for i, t in enumerate(BASIS):
        q = advance_flow(p, q)
        # Two adjustable shape functions, zero at both observed endpoints.
        demand = qn+(outlet-qn)*t + 4*t*(1-t)*(shape[0]+(2*t-1)*shape[1])
        new_inlet = p0+slope*((i+1)*STEP)
        net += (new_inlet-p[0])*VOL[0] + STEP*(q[0]-demand)
        p = ([new_inlet] +
             [p[j]+STEP*(q[j-1]-q[j])/VOL[j] for j in range(1,len(q))] +
             [p[-1]+STEP*(q[-1]-demand)/VOL[-1]])
        if min(p) <= 0 or demand <= 0:
            raise ValueError("invalid physical state")
    # Synchronize with t_end using only t_end pressures and the past momentum.
    plus = advance_flow(p, q)
    face = [(l+r)*.5 for l,r in zip(q, plus, strict=True)]
    model = {}
    for key in KEYS:
        j = GRID.index(int(key[1:]))
        if key[0] == "p":
            x = p[j]
        elif j == 0:
            x = face[0]+VOL[0]*slope
        elif j == len(q):
            x = outlet
        else:
            # Remove accumulation in the upstream half of the nodal volume.
            rate = (face[j-1]-face[j])/VOL[j]
            x = face[j-1] - rate*DX[j-1]*e.A/(2*e.C2)
        if not isfinite(x) or x <= 0:
            raise ValueError("invalid predicted measurement")
        model[key] = x
    defect = mass(p)-mass(start[0])-net
    if not isfinite(defect) or abs(defect) > 1e-5:
        raise ValueError("mass balance failure")
    return (p, q, model), defect


def infer(start, old, current):
    prev = start[2]
    inlet = current.get("p0", prev["p0"])
    outlet = current.get("q121", prev["q121"])
    scale = max(1., abs(outlet-prev["q121"])/3)
    weights = [scale**-2, (2*scale)**-2]
    observations = {}
    for k in ("p40","p81","p121"):
        if k in current and k in old:
            # Only the change in pressure is fitted, to avoid a permanent
            # discretization offset driving the inferred boundary history.
            observations[k] = (prev[k]+current[k]-old[k], 500.)
    for k in ("q0","q81"):
        if k in current:
            observations[k] = (current[k], .2)
    if "q121" not in current:
        # Keep a forecast across a missing boundary packet, publish nothing.
        propagated, defect = propagate(start, inlet, outlet, [0.,0.])
        return propagated, {}, dict(balance_kg=defect, status="held_demand")
    shape = [0., 0.]
    for _ in range(2):
        center = propagate(start, inlet, outlet, shape)[0][2]
        neighbors = [propagate(start, inlet, outlet, [shape[0]+a,shape[1]+b])[0][2]
                     for a,b in ((1.,0.),(0.,1.))]
        jac = {k:[sample[k]-center[k] for sample in neighbors] for k in KEYS}
        gram = [[sum(jac[k][i]*jac[k][j]/s**2 for k,(_,s) in observations.items())
                 for j in range(2)] for i in range(2)]
        det = gram[0][0]*gram[1][1]-gram[0][1]**2
        rhs = [sum(jac[k][i]*(v-center[k])/s**2 for k,(v,s) in observations.items())
               - weights[i]*shape[i] for i in range(2)]
        cov = e.inverse([[x + (weights[i] if i == j else 0.) for j,x in enumerate(row)]
                         for i,row in enumerate(gram)])
        shape = [v+e.dot(row,rhs) for v,row in zip(shape,cov,strict=True)]
    updated, defect = propagate(start, inlet, outlet, shape)
    variances = {k:e.variance(jac[k],cov) for k in e.TARGETS}
    trace = gram[0][0]+gram[1][1]
    diagnostic = dict(balance_kg=defect, shape_kg_s=shape, observed=list(observations),
                      gram_det_over_trace2=det/trace**2 if trace else 0.,
                      status="regularized")
    return updated, variances, diagnostic


def run(packets):
    state = None
    age = 0
    for i, sample in enumerate(packets):
        seen = sample["readings"]
        if (set(sample) != {"time_s","readings"} or sample["time_s"] != (i+1)*e.DT
                or any(type(v) not in (int,float) or not isfinite(v) or v <= 0 for v in seen.values())):
            raise ValueError("invalid observation packet")
        alarm = None
        if set(seen) == set(e.CHANNELS):
            alarm, _, clean, snapshot = e.screen(seen)
        elif i and set(seen) in (set(e.CHANNELS[:4]), set(e.CHANNELS[4:])):
            clean = seen
        else:
            raise ValueError("unknown sensors or incomplete first observation")
        age = 0 if "p0" in clean else age + e.DT
        if state is None:
            state = initial(snapshot[0])
            diagnostic = dict(status="initial", balance_kg=0.)
            targets = e.predict(snapshot, 0)["targets"]
        else:
            state, variances, diagnostic = infer(state, old, clean)
            targets = None
            if age <= e.DT and "q121" in clean:
                targets = {k:[state[2][k], 1.96*sqrt(variances[k]+e.FLOOR[k[0]]**2)]
                           for k in e.TARGETS}
        old = clean
        yield dict(time_s=sample["time_s"], alarm=alarm, targets=targets,
                   pressure_age_s=age, uncertain=True, diagnostics=diagnostic)


if __name__ == "__main__":
    for packet in run(map(json.loads, stdin)):
        print(json.dumps(packet, sort_keys=True, allow_nan=False), flush=True)
