"""Confrontation graphique de deux formes d'onde avec le témoin analytique E06."""
from pathlib import Path
import math
import statistics
import runpy

Fan = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'detente.py'))['Fan']

# Tiley, figures 7.1 et 7.2. Coordonnées des centres de marqueurs dans
# les recadrages documentés. Les deux sommets servent uniquement à normaliser.
# Echelles x et y en pixels pour 500 m/s et 10 MPa.
GRAPHS = {
    'CH4': ((870, 81), 534, 1074, 912, 1.30, {
        59: [(321, 524), (334, 520), (382, 499), (421, 478), (451, 461),
             (477, 440), (496, 424), (519, 400), (540, 383), (572, 365),
             (600, 340), (613, 325), (647, 305), (674, 273), (697, 252),
             (722, 226), (750, 200), (769, 190), (796, 169), (817, 155),
             (840, 132), (859, 114)],
        55: [(373, 475), (401, 447), (433, 433), (471, 413), (495, 395),
             (526, 379), (543, 360), (569, 345), (593, 323), (616, 304),
             (650, 284), (657, 269), (680, 250), (697, 237), (721, 214),
             (741, 204), (772, 173), (790, 155), (833, 123)]}),
    'Ar': ((726, 54), 543, 1096, 932, 5 / 3, {
        91: [(303, 547), (346, 509), (388, 467), (429, 423), (466, 379),
             (496, 342), (533, 299), (563, 261), (588, 222), (616, 179),
             (651, 140), (679, 101)]}),
}
DISTANCE = {59: 1.83, 55: 2.13, 91: .914}


def ratio(u, gamma):
    if not 0 <= u <= 1:
        raise ValueError("vitesse réduite hors du premier éventail")
    k = 2 / (gamma - 1)
    return ((k + u) / (k + 1)) ** (k + 2)


def evaluate(gas, offset=0.0):
    (x0, y0), dx, dy, zero, gamma, traces = GRAPHS[gas]
    # Axes légèrement inclinés, lus à chaque ordonnée.
    def speed(x, y):
        left = (32 + 4 * (zero - y) / dy if gas == 'CH4'
                else 5 + 7 * (zero - y) / dy)
        return (x - left) * 500 / (2 * dx)

    c = speed(x0, y0)
    p = (zero - y0) * 10 / dy + offset
    # Echelles équivalentes. Seul le produit gamma R T = c² intervient.
    fan = Fan(30.48, .0603, p * 1e6, 300, c*c / (gamma * 300), gamma, 101325.)
    rows = []
    for i, trace in traces.items():
        for x, y in trace:
            w = speed(x, y)
            observed = ((zero - y) * 10 / dy + offset) / p
            u = w / c
            predicted = ratio(u, gamma)
            t = DISTANCE[i] / w
            simulated = fan.state(DISTANCE[i], t).pressure_pa / fan.pressure_pa
            if not math.isclose(predicted, simulated, abs_tol=1e-12):
                raise ArithmeticError('désaccord avec Fan')
            # Enveloppe exploratoire, ±5 m/s et ±0,01 de la première lecture
            # plus ±5 px aux deux extrémités, valable pour ce corpus uniquement.
            dw = 5 + 5 * 500 / (2 * dx)
            dp = .01 * p + 5 * 10 / dy
            low = ratio(max(0, (w - dw) / (c + dw)), gamma)
            high = ratio(min(1, (w + dw) / (c - dw)), gamma)
            discordant = (low > (observed*p + dp) / (p - dp)
                          or high < (observed*p - dp) / (p + dp))
            rows.append((i, u, observed, predicted - observed, discordant))
    return c, p, rows


def summary(rows):
    errors = [100 * r[3] for r in rows]
    return (len(rows), statistics.fmean(errors), statistics.fmean(map(abs, errors)),
            max(map(abs, errors)), sum(r[4] for r in rows))


def chart():
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" width="900" height="402" viewBox="0 0 900 402">',
             '<title>Pressure normalized by peak pressure versus dimensionless speed</title>',
             '<rect width="900" height="402" fill="#ffffff"/>',
             '<g font-family="sans-serif" font-size="14" fill="#16304a">',
             '<text x="50" y="24">Pressure p / p₀</text>',
             '<path d="M330 20h40" stroke="#132f4f" stroke-width="3"/>',
             '<text x="380" y="24">Ideal expansion</text>',
             '<text x="578" y="24">Points read from Tiley’s figures</text>']
    colors = {59: '#007767', 55: '#c34b14', 91: '#006bab'}
    for j, gas in enumerate(GRAPHS):
        origin = 58 + 442 * j
        def pos(u, v):
            return f'{origin + u*365:.2f},{332 - 320*(v-.2):.2f}'
        for k in range(6):
            x = origin + k*73
            parts.append(f'<path d="M{x} 76V332" stroke="#dae1e7"/>')
            parts.append(f'<text x="{x}" y="354" text-anchor="middle">{k/5:g}</text>')
        for k in range(1, 6):
            y = 332 - (k-1)*64
            parts.append(f'<path d="M{origin} {y}h365" stroke="#dae1e7"/>')
            parts.append(f'<text x="{origin-12}" y="{y+5}" text-anchor="end">{k/5:g}</text>')
        parts.append(f'<text x="{origin}" y="56" font-weight="bold">{gas}</text>')
        for k, i in enumerate(GRAPHS[gas][-1]):
            parts.append(f'<text x="{origin+100+132*k}" y="56" fill="{colors[i]}">{DISTANCE[i]} m</text>')
        curve = ' '.join(pos(k/100, ratio(k/100, GRAPHS[gas][4])) for k in range(101))
        parts.append(f'<polyline points="{curve}" stroke="#132f4f" stroke-width="2" fill="none"/>')
        for i, u, v, _, _ in evaluate(gas)[2]:
            parts.append(f'<circle transform="translate({pos(u,v)})" r="3.5" fill="{colors[i]}"/>')
    parts.append('<text x="450" y="385" text-anchor="middle">Pressure level propagation speed w / w₀</text></g></svg>')
    return '\n'.join(parts) + '\n'


if __name__ == '__main__':
    for gas in GRAPHS:
        for delta in (0., .101325):
            c, p, rows = evaluate(gas, delta)
            print(gas, delta, c, p, summary(rows))
            for i in GRAPHS[gas][-1]:
                print(i, summary([r for r in rows if r[0] == i]))
