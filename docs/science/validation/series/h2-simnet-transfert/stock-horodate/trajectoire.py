"""Prepare observation streams and score a sealed physical proxy experiment."""

import argparse
import hashlib
import json
from math import ceil, sin
from pathlib import Path
import random
from statistics import mean


HERE = Path(__file__).resolve().parent
EPOCH = 1_798_000_000
STEP_S = 60
INTERVALS = 144
MODEL_FILES = ('protocole.md', 'trajectoire.py', 'estimer.py')
STREAM_FILES = ('nominal.jsonl', 'retards.jsonl')
PREDICTION_FILES = ('nominal.predictions.jsonl', 'retards.predictions.jsonl')


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def dump_lines(path, rows):
    with path.open('x') as stream:
        for row in rows:
            print(json.dumps(row, sort_keys=True), file=stream)


def benchmark(seed):
    disturbance = random.Random(seed)
    phase = [disturbance.uniform(0, 6.28) for _ in range(5)]
    instrument = random.Random(seed ^ 860163707)
    first, second = 16685.0, 12247.0
    truth = []
    events = []
    peak = 0.0
    for index in range(INTERVALS + 1):
        time = EPOCH + index * STEP_S
        inlet = 9.0 + 1.6 * sin(index / 10 + phase[0]) + 0.5 * sin(index / 2.4 + phase[4])
        outlet = 9.2 + 1.9 * sin(index / 7.3 + phase[1]) + 0.9 * sin(index / 2.9 + phase[2])
        outlet += 2.4 * max(0.0, 1.0 - abs(index - 61) / 12)
        transfer = 9.0 + 0.6 * sin(index / 4.7 + phase[2]) + (first - 16685) / 2100
        if index:
            first += (inlet - transfer) * STEP_S
            second += (transfer - outlet) * STEP_S
            truth.append((time, outlet))
            peak = max(peak, abs(inlet - outlet))
        t1 = 289.0 + 2.1 * sin(index / 13 + phase[3])
        t2 = 293.0 + 1.7 * sin(index / 17 + phase[4])
        readings = {'p1_pa': (first * 500.0 * t1 / 425.0, 300.0),
                    'p2_pa': (second * 500.0 * t2 / 318.0, 300.0),
                    't1_k': (t1, 0.05), 't2_k': (t2, 0.05), 'inlet_kg_s': (inlet, 0.045)}
        for channel, (value, error) in readings.items():
            if channel == 'inlet_kg_s' and index == 0:
                continue
            events.append({'time_s': time, 'received_s': time + instrument.randrange(4), 'channel': channel,
                           'value': value + instrument.uniform(-error, error)})
    return truth, events, peak


def stream(events, stress=False):
    arrivals = []
    for packet in events:
        time, channel = packet['time_s'], packet['channel']
        index = (time - EPOCH) // STEP_S
        if stress and index == 80 and channel == 'p2_pa':
            continue
        if stress and ((index == 31 and channel == 'inlet_kg_s') or (index == 58 and channel == 'p2_pa')):
            packet = dict(packet, received_s=time + 5)
        arrivals.append((packet['received_s'], False, packet))
    for index in range(INTERVALS + 1):
        time = EPOCH + index * STEP_S
        arrivals.append((time + 3, True, {'time_s': time, 'cycle_s': time + 3}))
    return [event for _, _, event in sorted(arrivals, key=lambda row: row[:2])]


def prepare(directory, seed):
    directory.mkdir()
    _, events, _ = benchmark(seed)
    dump_lines(directory / STREAM_FILES[0], stream(events))
    dump_lines(directory / STREAM_FILES[1], stream(events, stress=True))


def manifest(directory):
    return ({name: digest(HERE / name) for name in MODEL_FILES}
            | {name: digest(directory / name) for name in (*STREAM_FILES, *PREDICTION_FILES)})


def score(truth, path, expected_refusals):
    rows = [json.loads(row) for row in path.read_text().splitlines()]
    provided = [r['time_s'] for r in rows]
    expected = [EPOCH, *(time for time, _ in truth)]
    if provided != expected or any(r['cycle_s'] != r['time_s'] + 3 for r in rows):
        raise ValueError('grille de prédiction incomplète ou décalée')
    if rows[0]['status'] != 'warmup':
        raise ValueError('l’amorçage doit rester explicite')
    refused, checked = [], []
    for index, (row, (_, target)) in enumerate(zip(rows[1:], truth), start=1):
        if row['status'] == 'unobservable':
            refused.append(index)
            continue
        if row['status'] != 'estimated':
            raise ValueError('état de prédiction inconnu')
        checked.append((index, row, target))
    errors = [abs(row['estimate'] - y) for _, row, y in checked]
    peak_threshold = sorted(abs(y) for _, y in truth)[ceil(0.9 * len(truth)) - 1]
    peak = [(row, y) for _, row, y in checked if abs(y) >= peak_threshold]
    peak_expected = sum(abs(y) >= peak_threshold for _, y in truth)
    expected_observable_peaks = sum(abs(y) >= peak_threshold and i not in expected_refusals
                                    for i, (_, y) in enumerate(truth, start=1))
    paired = [(row, y) for _, row, y in checked if row['persistence'] is not None]
    peak_coverage = mean(row['lower'] <= y <= row['upper'] for row, y in peak)
    coverage = mean(row['lower'] <= y <= row['upper'] for _, row, y in checked)
    paired_mae = mean(abs(row['estimate'] - y) for row, y in paired)
    persistence_mae = mean(abs(row['persistence'] - y) for row, y in paired)
    metrics = {'samples': len(truth), 'estimates': len(errors), 'refused_cycles': refused,
               'MAE_kg_s': mean(errors), 'bias_kg_s': mean(row['estimate'] - y for _, row, y in checked),
               'max_kg_s': max(errors), 'max_cycle': checked[errors.index(max(errors))][0],
               'P95_kg_s': sorted(errors)[ceil(0.95 * len(errors)) - 1], 'coverage': coverage,
               'max_half_width_kg_s': max((row['upper'] - row['lower']) / 2 for _, row, _ in checked),
               'paired_persistence_count': len(paired), 'paired_MAE_kg_s': paired_mae,
               'persistence_MAE_kg_s': persistence_mae, 'peak_estimates': len(peak),
               'peak_expected': peak_expected, 'peak_coverage': peak_coverage,
               'peak_MAE_kg_s': mean(abs(row['estimate'] - y) for row, y in peak),
               'steady_MAE_kg_s': mean(abs(row['steady'] - y) for _, row, y in checked),
               'peak_steady_MAE_kg_s': mean(abs(row['steady'] - y) for row, y in peak)}
    metrics['passed'] = (refused == expected_refusals and len(peak) == expected_observable_peaks
                         and metrics['max_kg_s'] <= 0.5 and coverage >= 0.9 and peak_coverage >= 0.9
                         and paired_mae < persistence_mae and metrics['MAE_kg_s'] < metrics['steady_MAE_kg_s']
                         and metrics['peak_MAE_kg_s'] < metrics['peak_steady_MAE_kg_s'])
    return metrics


def evaluate(directory, seed, seal_hash):
    seal = directory / 'scelle.json'
    if digest(seal) != seal_hash or manifest(directory) != json.loads(seal.read_text()):
        raise ValueError('empreintes avant notation incompatibles')
    truth, events, peak = benchmark(seed)
    for name, stress in zip(STREAM_FILES, (False, True)):
        if [json.loads(row) for row in (directory / name).read_text().splitlines()] != stream(events, stress):
            raise ValueError('projection d’observations non conforme')
    nominal = score(truth, directory / PREDICTION_FILES[0], [])
    stress = score(truth, directory / PREDICTION_FILES[1], [31, 58, 80, 81])
    return {'scelle_sha256': seal_hash, 'seed': seed, 'normal': nominal, 'retards': stress,
            'max_absolute_stock_change_rate_kg_s': peak, 'passed': nominal['passed'] and stress['passed']}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('prepare', 'commit', 'score'))
    parser.add_argument('directory', type=Path)
    parser.add_argument('--seed', type=int)
    parser.add_argument('--seal')
    args = parser.parse_args()
    if args.action == 'commit':
        with (args.directory / 'scelle.json').open('x') as handle:
            print(json.dumps(manifest(args.directory), sort_keys=True, indent=2), file=handle)
        print(digest(args.directory / 'scelle.json'))
        return 0
    if args.seed is None:
        parser.error('--seed est requis pour la préparation ou la notation')
    if args.action == 'prepare':
        prepare(args.directory, args.seed)
        return 0
    if args.seal is None:
        parser.error('--seal est requis pour noter')
    report = evaluate(args.directory, args.seed, args.seal)
    print(json.dumps(report, sort_keys=True, indent=2))
    return 0 if report['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
