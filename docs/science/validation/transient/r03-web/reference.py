"""Référence acoustique et transport de caractéristiques avec frottement local."""
import json
import math
from hashlib import sha256
from pathlib import Path

RAW = Path(__file__).with_name('contract.json').read_bytes()
SHA = sha256(RAW).hexdigest()
if SHA != '72c850d1e328918086f38453936b688a30879f4d6b931dac914468ecb8a034a4':
    raise ValueError('contrat modifié')
C = json.loads(RAW)
P, D, L = C['p0_pa'], C['diameter_m'], C['length_m']
A = math.pi*D*D/4
SOUND = math.sqrt(C['specific_gas_constant_j_kg_k']*C['temperature_k'])
Z = SOUND/A
M0 = A*L*P/(SOUND*SOUND)
TRAVEL = L/SOUND
H = C['horizon_s']
T = C['crossing_s']
Q = C['pressure_scale_pa']/Z
LABELS = ('pressure_pa','flow_kg_s','stock_kg')
LIMITS = dict(zip(LABELS,[C['point_fraction']*x for x in
                           (C['pressure_scale_pa'],Q,C['inventory_scale_kg'])]))


def ramp(t):
    """Amplitude en Pa et primitive en Pa s de la baisse de pression."""
    if t <= 0:
        return 0.,0.
    total = 0.
    for (a,pa),(b,pb) in zip(C['source_pa'],C['source_pa'][1:]):
        d = (P-pa) + (pa-pb)*(min(t,b)-a)/(b-a)
        total += (min(t,b)-a)*(P-pa+d)/2.
        if t <= b:
            return d,total
    raise ValueError('temps hors domaine acoustique')


def acoustic(t):
    d, integral = ramp(t)
    return (P-2*ramp(t-TRAVEL)[0], -d/Z, M0-integral/Z)


# SI. Méthane CH4, Lee-Gonzalez-Eakin aux faibles débits, Darcy de Nikuradse.
rankine = C['temperature_k']*1.8
molar = 16.04246
k = 1e-7*(9.379+0.01607*molar)*rankine**1.5/(209.2+19.26*molar+rankine)
x = 3.448 + 986.4/rankine + 0.01009*molar
y = 2.447 - 0.2224*x
full = (-2*math.log10(C['roughness_m']/(3.7*D)))**-2


def drag(q,rho):
    mu = k*math.exp(x*(rho/1000.)**y)
    re = 4*abs(q)/(math.pi*D*mu)
    blend = min(1.,max(0.,(re-2000)/2000))
    smooth = blend**3*(10+blend*(-15+6*blend))
    weight = (1-smooth)*16*math.pi*D*mu + smooth*full*abs(q)
    return -weight*q/(2*D*A*rho)


def characteristics(n, friction=True):
    """Caractéristiques décalées d'une cellule, demi-pas source au point milieu.

    L'entrée reste ouverte. Jusqu'à 8 s, p(L) est indépendante de la fermeture
    tardive et le stock au-delà de l'action se déduit de la conservation.
    """
    dt = TRAVEL/n
    right,left = [0.]*(n+1),[0.]*(n+1)
    stock,q = M0,0.
    result = {0.:(P,0.,M0)}
    def source_half():
        for i in range(n):
            rho = (P + .5*(right[i]+left[i]))/(SOUND*SOUND)
            qi = .5*(right[i]-left[i])/Z
            if qi == 0:
                continue
            mid = qi+.25*dt*drag(qi,rho)
            shift = .5*dt*Z*drag(mid,rho)
            right[i] += shift
            left[i] -= shift
    for j in range(1,round(H/dt)+1):
        t = j*dt
        if friction:
            source_half()
        right,left = [0.,*right[:-1]],[*left[1:],0.]
        right[0] = -2*ramp(t)[0]-left[0]
        left[-1] = right[-1]
        if friction:
            source_half()
        current = .5*(right[0]-left[0])/Z
        stock += dt*(q+current)/2
        q = current
        result[t] = P+right[-1],q,stock
    return result


def crossing(points,threshold):
    t0,p0 = 0.,P
    for t,p in points:
        if p0 >= threshold and p < threshold:
            return t0+(t-t0)*(p0-threshold)/(p0-p)
        t0,p0=t,p
    return None


def maxima(one,other):
    return {key:max(abs(values[i] - other[t][i]) for t,values in one.items())
            for i,key in enumerate(LABELS)}


def references():
    low,high = [characteristics(n) for n in C['characteristics_cells']]
    exact = {t:acoustic(t) for t in high}
    errors = maxima(low,high)
    crossings = [crossing(((t,v[0]) for t,v in ref.items()),C['close_below_pa']) for ref in (low,high)]
    if not (all(errors[k]<=LIMITS[k] for k in LABELS)
            and all(min(row[0] for row in ref.values()) > C['unreachable_below_pa'] for ref in (low,high))
            and all(t is not None and math.floor(t/dt)==math.floor(T/dt)
                    for t in crossings for _,dt in C['grids'])):
        raise ValueError('référence dissipative non résolue')
    return high,dict(max_difference_two_grids=errors,
                     friction_minus_acoustic_abs_max=maxima(high,exact),
                     trigger_estimate_s=crossings,acoustic_crossing_s=T,analytic_front_s=TRAVEL,
                     signal_100pa_s=crossing(((t,v[0]) for t,v in high.items()),P-100))
