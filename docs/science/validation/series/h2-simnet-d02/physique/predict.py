"""Reconstruction causale PS2 et MFS4 sur les entrées D01 autorisées."""

import argparse
import csv
from hashlib import sha256
import importlib.util
import json
from math import ceil, hypot, sqrt
from pathlib import Path
from statistics import mean

HERE = Path(__file__).resolve().parent
FIT_START, FIT_END = 600, 2800
FILTER_LENGTH, BLOCK_LENGTH = 61, 200


def import_d02(path):
    spec = importlib.util.spec_from_file_location('d02', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def write_json(path, data):
    with path.open('x') as out:
        out.write(json.dumps(data, indent=2, allow_nan=False, sort_keys=True) + '\n')


def rolling_mean(values, length=FILTER_LENGTH):
    cumulative = [0.0]
    for value in values:
        cumulative.append(cumulative[-1] + value)
    return [(cumulative[i] - cumulative[max(0, i - length)]) / min(i, length)
            for i in range(1, len(cumulative))]


def pressure(inputs, first_second):
    return [value + 300_000.0 + 10.0 * max(0, second - 10)
            for second, value in enumerate(inputs['PS7'], first_second)]


def heads(inputs, valid_start):
    needed = ('PS3', 'PS4', 'PS5', 'PS9', 'PS10', 'PS12')
    measured = {channel: rolling_mean(inputs[channel]) for channel in needed}
    upper = [(left + right) / 2 for left, right in zip(measured['PS3'], measured['PS12'], strict=True)]
    lower = [(left + right) / 2 for left, right in zip(measured['PS4'], measured['PS9'], strict=True)]

    def head(upstream, downstream):
        rows = list(zip(upstream, downstream, strict=True))
        if any(up <= down for up, down in rows[valid_start:]):
            raise ValueError('Chute de pression incompatible avec le sens nominal')
        return [sqrt(max(0.0, (up + down) * (up - down))) / 1e6 for up, down in rows]

    return head(measured['PS10'], measured['PS5']), head(upper, lower)


def fit_affine(x, y):
    center = mean(x)
    target = mean(y)
    delta = [value - center for value in x]
    variance = sum(value * value for value in delta)
    if variance <= 0.0:
        raise ValueError('Prédicteur de débit sans variation')
    slope = sum(dx * (value - target) for dx, value in zip(delta, y, strict=True)) / variance
    if slope <= 0.0:
        raise ValueError('Pente du débit incompatible avec la chute de pression')
    return target - slope * center, slope


def fit_flow(features, flow):
    training = slice(FIT_START, FIT_END)
    xfit = [head[training] for head in features]
    yfit = flow[training]
    full = [fit_affine(head, yfit) for head in xfit]
    replicates = []
    for begin in range(0, len(yfit), BLOCK_LENGTH):
        end = begin + BLOCK_LENGTH
        target = yfit[:begin] + yfit[end:]
        replicates.append([fit_affine(head[:begin] + head[end:], target) for head in xfit])
    bounds = [(min(head), max(head)) for head in xfit]
    return full, replicates, bounds


def flow_rows(features, coefficients, replicates, bounds, noise):
    def estimate(coef, x):
        return [a + b * value for (a, b), value in zip(coef, x, strict=True)]

    for x in zip(*features, strict=True):
        models = estimate(coefficients, x)
        fitted = [mean(estimate(rep, x)) for rep in replicates]
        center = mean(fitted)
        jackknife = sqrt((len(fitted) - 1) / len(fitted) * sum((value - center)**2 for value in fitted))
        model_disagreement = abs(models[0] - models[1]) / 2
        scale = hypot(noise, model_disagreement, jackknife)
        outside = any(not low <= value <= high for value, (low, high) in zip(x, bounds, strict=True))
        yield mean(models), scale, outside


def quantile95(values):
    return sorted(values)[ceil(0.95 * (len(values) + 1)) - 1]


def write_predictions(path, rows, first_second, persistence, factor):
    with path.open('x', newline='') as out:
        writer = csv.writer(out, lineterminator='\n')
        writer.writerow(('utc_ms', 'estimate', 'lower', 'upper', 'persistence', 'status'))
        for second, (value, scale, outside) in enumerate(rows, first_second):
            width = scale * factor
            writer.writerow((second * 1000, value, value - width, value + width, persistence,
                             'extrapolation' if outside else 'in_range'))


def predict(calibration_path, observations_path, output, d02_path):
    d02 = import_d02(d02_path)
    start, stop = d02.EVAL_START, d02.EVAL_END
    calibration, noise = d02.load(calibration_path, d02.CHANNELS, 0, d02.CALIBRATION_END)
    observations, observation_noise = d02.load(observations_path, d02.FEATURES, start, stop)
    if any(noise[key] != value for key, value in observation_noise.items()):
        raise ValueError('Incertitudes incohérentes entre les périodes')

    residuals = [abs(estimate - measured) for estimate, measured in
                 zip(pressure(calibration, 0), calibration['PS2'], strict=True)]
    sigma = hypot(noise['PS2'], noise['PS7'])
    compatibility = quantile95(residuals)
    if compatibility > 3 * sigma:
        raise ValueError('Commande de la source de pression incompatible avec la calibration')
    pressure_width = quantile95(residuals[FIT_END:])
    ps7_min, ps7_max = min(calibration['PS7']), max(calibration['PS7'])
    ps7_outside = [not ps7_min <= value <= ps7_max for value in observations['PS7']]
    pressure_rows = [(value, 1.0, outside or second >= d02.CALIBRATION_END)
                     for second, (value, outside) in
                     enumerate(zip(pressure(observations, start), ps7_outside, strict=True), start)]

    calibration_heads = heads(calibration, FIT_START)
    observation_heads = heads(observations, 0)
    coef, replicates, bounds = fit_flow(calibration_heads, calibration['MFS4'])
    flow_cal = list(flow_rows(calibration_heads, coef, replicates, bounds, noise['MFS4']))
    flow_multiplier = quantile95([abs(estimate - measured) / scale
                                  for (estimate, scale, _), measured in
                                  zip(flow_cal[FIT_END:], calibration['MFS4'][FIT_END:], strict=True)])
    predicted_flow = list(flow_rows(observation_heads, coef, replicates, bounds, noise['MFS4']))

    output.mkdir()
    write_predictions(output / 'PS2.csv', pressure_rows, start, calibration['PS2'][-1], pressure_width)
    write_predictions(output / 'MFS4.csv', predicted_flow, start, calibration['MFS4'][-1], flow_multiplier)
    write_json(output / 'model.json', {
        'pressure': {'ps7_bounds_pa': [ps7_min, ps7_max], 'ps7_extrapolation_count': sum(ps7_outside),
                     'combined_noise_pa': sigma, 'calibration_p95_abs_pa': compatibility,
                     'half_width_pa': pressure_width},
        'flow': {'bounds_mpa': bounds, 'coefficients': coef, 'jackknife_coefficients': replicates,
                 'noise_kg_s': noise['MFS4'], 'multiplier95': flow_multiplier},
    })
    write_json(output / 'seal.json', {
        'predictions': {name: digest(output / name) for name in ('PS2.csv', 'MFS4.csv')},
        'model': digest(output / 'model.json'),
        'inputs': {'calibration.json': digest(calibration_path), 'observations.json': digest(observations_path)},
        'recipe': {path.name: digest(path) for path in
                   (HERE / 'protocole.md', HERE / 'predict.py', HERE / 'evaluate.py', HERE / 'test_predict.py')},
        'reference_loader': digest(d02_path),
        'reference_scoring': digest(d02_path.with_name('score.py')),
    })


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('calibration', 'observations', 'output', 'd02_predict'):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    predict(args.calibration, args.observations, args.output, args.d02_predict)
