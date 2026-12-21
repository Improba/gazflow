"""Linear acoustic analogue, box scheme on a folded outgoing/return characteristic."""
import math

from reference import P, TRAVEL, ramp


def propagation(n, times, action, restarts):
    """Pressure at the closed downstream end, using the given accepted time grid."""
    gamma = 2 - math.sqrt(2)
    a = -(1 - gamma)**2 / (gamma * (2 - gamma))
    wave = [0.] * (2*n + 1)

    def step(state, dt, end, closed, kind, middle=None):
        courant = dt*n / TRAVEL
        r = 2*courant if kind == "euler" else gamma*courant
        ratio = (r - 1) / (1 + r)
        # Particular solution with zero incoming characteristic.
        target = [0.]
        for j in range(1, len(state)):
            b = state[j] + state[j-1]
            if kind == "tr":
                b -= r * (state[j] - state[j-1])
            if kind == "bdf":
                b = a*b + (1-a)*(middle[j] + middle[j-1])
            target.append(ratio*target[-1] + b/(1+r))
        # Recover the incoming value from the return at node 2n.
        sign = 1 if closed else -1
        source = 0 if closed else 2*ramp(end)[0]
        offset = (source + sign*target[-1]) / (1 - sign*ratio**(2*n))
        for j in range(len(target)):
            target[j] += offset
            offset *= ratio
        return target

    previous = 0.
    pressure = {}
    for t in times:
        dt = t - previous
        if t > action and restarts:
            wave = step(wave, dt, t, True, "euler")
            restarts -= 1
        else:
            middle = step(wave, dt, previous + gamma*dt, t > action, "tr")
            wave = step(wave, dt, t, t > action, "bdf", middle)
        pressure[t] = P - wave[n]
        previous = t
    return pressure
