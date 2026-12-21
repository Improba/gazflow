"""Estimate a hidden interval-average outlet flow from causally received packets."""

import json
from math import isfinite
import sys


PRESSURES = ('p1_pa', 'p2_pa')
TEMPERATURES = ('t1_k', 't2_k')
INFLOW = 'inlet_kg_s'
CHANNELS = set((*PRESSURES, *TEMPERATURES, INFLOW))
VOLUMES_M3 = (425.0, 318.0)
GAS_CONSTANT = 500.0
PRESSURE_ERROR_PA = 300.0
TEMPERATURE_ERROR_K = 0.05
INFLOW_ERROR_KG_S = 0.045
PERIOD_S = 60
WAIT_S = 3


def stock(frame):
    minimum = maximum = 0.0
    for volume, pressure, temperature in zip(VOLUMES_M3, PRESSURES, TEMPERATURES):
        p, t = frame[pressure], frame[temperature]
        if p <= PRESSURE_ERROR_PA or t <= TEMPERATURE_ERROR_K:
            raise ValueError('pression ou température absolue hors domaine')
        minimum += volume * (p - PRESSURE_ERROR_PA) / (GAS_CONSTANT * (t + TEMPERATURE_ERROR_K))
        maximum += volume * (p + PRESSURE_ERROR_PA) / (GAS_CONSTANT * (t - TEMPERATURE_ERROR_K))
    return minimum, maximum


def estimate(lines):
    frames = {}
    last_receipt = last_time = None
    last_estimate = None
    for line in lines:
        event = json.loads(line)
        match event:
            case {'time_s': time, 'received_s': receipt, 'channel': channel, 'value': value} if len(event) == 4:
                if (type(time) is not int or type(receipt) is not int or receipt < time
                        or channel not in CHANNELS or type(value) not in (int, float) or not isfinite(value)):
                    raise ValueError('paquet invalide')
                if last_receipt is not None and receipt < last_receipt:
                    raise ValueError('réception hors ordre')
                last_receipt = receipt
                if last_time is not None and time < last_time:
                    continue  # Too old to provide either endpoint of a future interval.
                frame = frames.setdefault(time, {})
                if channel in frame:
                    raise ValueError('voie dupliquée')
                frame[channel] = value
            case {'time_s': time, 'cycle_s': cycle} if len(event) == 2:
                if (type(time) is not int or type(cycle) is not int or cycle != time + WAIT_S
                        or (last_time is not None and time != last_time + PERIOD_S)
                        or (last_receipt is not None and last_receipt > cycle)):
                    raise ValueError('cycle incohérent avec le temps de réception')
                last_receipt = cycle
                current = frames.get(time, {})
                previous = frames.get(time - PERIOD_S, {})
                required = set((*PRESSURES, *TEMPERATURES))
                prediction = {'time_s': time, 'cycle_s': cycle, 'status': 'unobservable'}
                if last_time is None:
                    prediction['status'] = 'warmup'
                elif required <= previous.keys() and CHANNELS <= current.keys():
                    before_low, before_high = stock(previous)
                    after_low, after_high = stock(current)
                    inlet = current[INFLOW]
                    low = inlet - INFLOW_ERROR_KG_S - (after_high - before_low) / PERIOD_S
                    high = inlet + INFLOW_ERROR_KG_S - (after_low - before_high) / PERIOD_S
                    prediction |= {'status': 'estimated', 'lower': low, 'upper': high,
                                   'estimate': (low + high) / 2, 'steady': inlet,
                                   'persistence': last_estimate}
                yield prediction
                last_time = time
                last_estimate = prediction.get('estimate')
                frames.pop(time - PERIOD_S, None)
            case _:
                raise ValueError('type ou contenu de message interdit')


if __name__ == '__main__':
    for result in estimate(sys.stdin):
        print(json.dumps(result, sort_keys=True))
