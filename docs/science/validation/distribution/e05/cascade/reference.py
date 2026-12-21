"""Independent pressure-squared solution of the tapped low-pressure loop."""

from decimal import Decimal as D, localcontext
import json


PI = D('3.1415926535897932384626433832795028841971693993751')
SOURCE_PA = D(104525)
SET_1_PA = D(104000)
SET_2_PA = D(103400)
FLOOR_PA = D(103350)
ATMOSPHERE_PA = D(101325)
TAP_KG_S = D('0.003')


def resistance(length_m, diameter_mm):
    diameter = D(diameter_mm) / 1000
    area = PI * diameter ** 2 / 4
    return D('0.02') * D(length_m) * 500 * 300 / (diameter * area ** 2)


def square_drop(coefficient, flow):
    return coefficient * flow * abs(flow)


def point(diameter_mm, demand_kg_s):
    upper = resistance(175, 75)
    lower = resistance(175, diameter_mm)

    def loop_error(q_av):
        q_ua = q_av + TAP_KG_S
        q_lower = demand_kg_s - q_av
        return square_drop(upper, q_ua) + square_drop(upper, q_av) - 2 * square_drop(lower, q_lower)

    # The upper drop increases strictly with q_av, while the lower drop decreases.
    low, high = -TAP_KG_S, demand_kg_s
    assert loop_error(low) < 0 < loop_error(high)
    for _ in range(144):
        middle = (low + high) / 2
        if loop_error(middle) > 0:
            high = middle
        else:
            low = middle
    q_av = (low + high) / 2
    q_ua = q_av + TAP_KG_S
    q_lower = demand_kg_s - q_av
    assert abs(loop_error(q_av)) < D('1e-32')

    p_a = (SET_1_PA ** 2 - square_drop(upper, q_ua)).sqrt()
    p_b = (SET_1_PA ** 2 - square_drop(lower, q_lower)).sqrt()
    p_v = (SET_1_PA ** 2 - 2 * square_drop(lower, q_lower)).sqrt()
    p_d = min(p_v, SET_2_PA)
    return {
        'diameter_mm': diameter_mm,
        'demand_kg_s': float(demand_kg_s),
        'flow_kg_s': {key: float(value) for key, value in {
            'r1': demand_kg_s + TAP_KG_S, 'ua': q_ua, 'av': q_av,
            'ub': q_lower, 'bv': q_lower, 'r2': demand_kg_s,
        }.items()},
        'pressure_pa_abs': {key: float(value) for key, value in {
            's': SOURCE_PA, 'u': SET_1_PA, 'a': p_a, 'b': p_b, 'v': p_v, 'd': p_d,
        }.items()},
        'delivery_pa_gauge': float(p_d - ATMOSPHERE_PA),
        'delivery_margin_pa': float(p_d - FLOOR_PA),
        'second_regulates': p_v > SET_2_PA,
    }


if __name__ == '__main__':
    with localcontext() as context:
        context.prec = 50
        expected = [point(diameter, D(demand)) for diameter in (63, 90) for demand in ('.001', '.008', '.024')]
    print(json.dumps(expected, indent=2, allow_nan=False))
