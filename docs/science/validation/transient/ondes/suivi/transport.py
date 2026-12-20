"""Conduite isotherme idéale sans convection. Volumes finis caractéristiques."""
import math
from dataclasses import dataclass


def slopes(values):
    """Pentes minmod, reconstruction constante aux deux extrémités."""
    s = [0.] * len(values)
    for i in range(1, len(values)-1):
        a, b = values[i]-values[i-1], values[i+1]-values[i]
        if a*b > 0:
            s[i] = a if abs(a)<abs(b) else b
    return s


@dataclass(frozen=True)
class Jump:
    x: float
    left: float
    right: float


def reconstruct(v, s, x, ghost_left, ghost_right):
    """Coupe à l'intérieur d'une maille, limitée par ses deux voisines."""
    i = math.floor(x)
    w = x-i
    if not w:
        return
    lo = v[i-1] if i>0 else ghost_left
    hi = v[i+1] if i+1<len(v) else ghost_right
    mean = v[i]
    if (mean-lo)*(hi-mean) > 0:
        jump = math.copysign(min(abs(mean-lo)/(1-w), abs(hi-mean)/w), hi-lo)
        s[i] = Jump(x, mean-(1-w)*jump, mean+w*jump)


def integral(v, s, a, b):
    """Intégrale sur [a, b] en unités de maille."""
    total = 0.
    while a < b:
        i = int(a)
        end = min(i+1, b)
        row = s[i]
        if isinstance(row, Jump):
            cut = min(end, max(a, row.x))
            total += (cut-a)*row.left+(end-cut)*row.right
        else:
            total += (end-a)*(v[i]+.5*(end+a-2*i-1)*row)
        a = end
    return total


def incident(v, s, foot, side):
    """Trace au pied, limite temporelle à gauche."""
    i = math.ceil(foot)-1 if side<0 else math.floor(foot)
    row = s[i]
    if isinstance(row, Jump):
        return row.left if foot<row.x or (foot==row.x and side<0) else row.right
    return v[i]+(foot-i-.5)*row


@dataclass
class Step:
    t: float
    inlet_pa: float
    outlet_pa: float
    flow: float
    mass: float
    inlet_kg: float
    defect_kg: float
    local_defect_kg: float
    outlet_kg: float


class Pipe:
    """Moyennes des invariants acoustiques relatifs par maille."""

    def __init__(self, config, n, friction=True):
        self.n = n
        self.dx = config['length_m']/n
        self.p0 = config['p0_pa']
        self.d = config['diameter_m']
        self.area = math.pi*self.d**2/4
        self.c2 = config['temperature_k']*config['specific_gas_constant_j_kg_k']
        self.c = math.sqrt(self.c2)
        self.z = self.c/self.area
        self.kg_pa = self.dx*self.area/self.c2
        self.source = config['source_pa']
        self.friction = friction
        self.darcy = .25/math.log10(config['roughness_m']/(3.7*self.d))**2
        tr = 1.8*config['temperature_k']
        mm = 16.04246
        self.k = (9.379+.01607*mm)*tr**1.5*1.e-7/(209.2+19.26*mm+tr)
        self.x = 3.448+986.4/tr+.01009*mm
        self.y = 2.447-.2224*self.x
        self.front = None
        self.t = 0.
        self.r, self.l = [0.]*n, [0.]*n

    def pressure(self, t):
        for (a, p), (b, q) in zip(self.source, self.source[1:]):
            if a<=t<=b:
                return p-self.p0+(q-p)*(t-a)/(b-a)
        raise ValueError('commande hors domaine')

    def damping(self, q, rho):
        mu = self.k*math.exp(self.x*(.001*rho)**self.y)
        re = abs(q)*4/(math.pi*mu*self.d)
        a = max(0., min(1., (re-2000)/2000))
        w = a**3*(10+a*(6*a-15))
        g = (1-w)*16*math.pi*self.d*mu+w*self.darcy*abs(q)
        return g/(2*self.d*self.area*rho)

    def relax(self, h):
        if not self.friction:
            return
        for i, (r, l) in enumerate(zip(self.r, self.l)):
            delta = .5*(r-l)
            if delta == 0:
                continue
            rho = (self.p0+.5*(r+l))/self.c2
            q = delta/self.z
            # Exponentielle de la fréquence de dissipation prédite à mi-étape.
            mid = q*math.exp(-.5*h*self.damping(q, rho))
            shift = delta*math.expm1(-h*self.damping(mid, rho))
            self.r[i] += shift
            self.l[i] -= shift

    def stock(self):
        return self.kg_pa*(self.n*self.p0+.5*(math.fsum(self.r)+math.fsum(self.l)))

    def advance(self, end, closed):
        """Un transport conservatif encadré par deux relaxations locales."""
        h = end-self.t
        u = h*self.c/self.dx
        n = self.n
        if not 0<u<n:
            raise ValueError('traversée multiple ou pas nul')
        if not closed and any(self.t<t<end for t, _ in self.source):
            raise ValueError('rupture intérieure de la commande')
        if not closed and self.front is not None:
            raise ValueError('réouverture hors périmètre')
        if not closed and not self.source[0][0] <= self.t < end <= self.source[-1][0]:
            raise ValueError('commande hors domaine')
        old = self.stock()
        before = [r+l for r, l in zip(self.r, self.l)]
        self.relax(.5*h)
        r, l = self.r, self.l
        sr, sl = slopes(r), slopes(l)
        if closed:
            # Trajet déplié de l'unique saut, puis réflexions aux deux parois.
            x = self.front or 0.
            if x<n:
                reconstruct(r, sr, x, l[0], l[-1])
            else:
                reconstruct(l, sl, 2*n-x, r[0], r[-1])
            self.front = (x+u)%(2*n)
        # Intégrales de chaque famille balayées devant chaque face.
        plus, minus = [], []
        for j in range(n+1):
            a, b = j-u, j+u
            fr = integral(r, sr, max(a, 0), j)
            fl = integral(l, sl, j, min(n, b))
            # Symétrie à une paroi. À pression imposée, R = 2 p' - L.
            if a<0:
                outgoing = integral(l, sl, 0, -a)
                ta = end if j==0 else self.t+h*(-a)/u
                fr += outgoing if closed else (-a)*(self.pressure(self.t)+self.pressure(ta))-outgoing
            if b>n:
                fl += integral(r, sr, 2*n-b, n)
            plus.append(fr)
            minus.append(fl)
        flux = [.5*self.kg_pa*(a-b) for a, b in zip(plus, minus)]
        self.r = [v+(plus[i]-plus[i+1]) for i, v in enumerate(r)]
        self.l = [v+(minus[i+1]-minus[i]) for i, v in enumerate(l)]
        self.relax(.5*h)
        local = max(abs(.5*self.kg_pa*(self.r[i]+self.l[i]-before[i])-flux[i]+flux[i+1])
                    for i in range(n))
        mass = self.stock()
        # Les traces de sortie ne servent pas à reconstruire le flux intégré.
        incoming = incident(l, sl, u, -1)
        outlet = incident(r, sr, n-u, 1)
        pin = incoming if closed else self.pressure(end)
        self.t = end
        return Step(end, self.p0+pin, self.p0+outlet, (pin-incoming)/self.z,
                    mass, flux[0], mass-old-flux[0]+flux[-1], local, flux[-1])


def run(config, n, dt, threshold, friction=True):
    """Calendrier du témoin R03, sans donnée de sortie ni date de fermeture fournie."""
    pipe = Pipe(config, n, friction)
    horizon = config['horizon_s']
    action = None
    samples = []
    while pipe.t<horizon:
        # Pas imposé, reprise au demi-pas, raccord avec plancher TR-BDF2.
        remaining = horizon-pipe.t
        h = min(dt, remaining)
        if pipe.t==action:
            h = .5*dt
        else:
            tail = remaining-h
            floor = .5/(1-math.sqrt(.5))*pipe.dx/pipe.c
            if tail < floor*math.ceil(tail/dt):
                h = remaining/math.ceil(remaining/dt)
        step = pipe.advance(pipe.t+h, action is not None)
        samples.append(step)
        if action is None and step.outlet_pa<threshold:
            action = step.t
    return action, samples
