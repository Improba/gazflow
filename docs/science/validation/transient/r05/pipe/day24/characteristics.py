"""Linear acoustic witness. No GazFlow input, interface iteration or nonlinear solver."""
import math

L, S, V = 10_000., .05, 1000.
C = math.sqrt(150000.)
K = S * C / V
PHASES = [(5400, 2.), (10800, 8.), (86400, 5.)]


def flow_command(t):
    # Value on the step ending at t, before a possible change of supply.
    return next(feed for end, feed in PHASES if t <= end)


def total_mass(t):
    return 27000 - 3 * min(t, 5400) + 3 * min(max(t - 5400, 0), 5400)


def first_echo(feed, s):
    """Unconstrained tank increment after restart, up to two round trips."""
    a = K * s
    if not 0 <= a <= 2:
        raise ValueError("outside the first echo interval")
    z = max(a - 1, 0.)
    return (feed - 2.) / K * (1 - math.exp(-a) + 2 * (1 - (1 + z) * math.exp(-z))) - 2 * s


def advance(old, dt, feed):
    """Close the two characteristic recurrences algebraically with the tank and load."""
    n = len(old) - 1
    courant = C * dt * n / L
    b = 1 / (1 + 2 * courant)
    a = 1 - 2 * b

    def propagate(values, first):
        result = [first]
        for x, y in zip(values, values[1:]):
            result.append(a * result[-1] + b * (x+y))
        return result

    plus = [q + S*p/C for p, q in old]
    minus = [q - S*p/C for p, q in reversed(old)]
    f = propagate(plus, 0.)[-1]
    g = propagate(minus, 0.)[-1]
    r = a**n
    z = K * dt
    h = S * old[0][0]/C + z * feed
    q0 = ((1-r*r)*h + r*(10-f) + g)/(1+z+r*r*(1-z))
    forward = propagate(plus, h + (1-z)*q0)
    backward = propagate(minus, 10 - forward[-1])
    return [((x-y)*C/(2*S), (x+y)/2) for x, y in zip(forward, reversed(backward), strict=True)]
