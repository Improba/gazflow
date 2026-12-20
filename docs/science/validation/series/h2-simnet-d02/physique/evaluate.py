"""Vérifie le scellé R12 puis applique l'évaluateur D02 aux cibles réservées."""

import argparse
import csv
import json
from math import ceil
from pathlib import Path
from statistics import mean, median

from predict import HERE, digest, import_d02


def evaluate(predictions, withheld, d02_path):
    seal_path = predictions / 'seal.json'
    seal = json.loads(seal_path.read_bytes())
    for name in ('protocole.md', 'predict.py', 'evaluate.py', 'test_predict.py'):
        if digest(HERE / name) != seal['recipe'][name]:
            raise ValueError(f'Scellé modifié pour {name}')
    if digest(predictions / 'model.json') != seal['model']:
        raise ValueError('Scellé modifié pour model.json')
    if digest(d02_path) != seal['reference_scoring']:
        raise ValueError('Scellé modifié pour le score D02')
    report = import_d02(d02_path).score(predictions, withheld, seal_path)
    truth = json.loads(withheld.read_bytes())
    for sensor, metrics in report.items():
        rows = list(csv.DictReader((predictions / f'{sensor}.csv').read_text().splitlines()))
        widths = []
        scores = []
        for row, actual in zip(rows, truth, strict=True):
            low, high = float(row['lower']), float(row['upper'])
            widths.append((high - low) / 2)
            # Score d'intervalle de Winkler pour une couverture de 90 %.
            scores.append(high - low + 20 * max(0.0, low - actual[sensor], actual[sensor] - high))
        metrics['half_width'] = {'mean': mean(widths), 'median': median(widths),
                                 'p95': sorted(widths)[ceil(0.95 * len(widths)) - 1]}
        metrics['interval_score_90'] = mean(scores)
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('predictions', 'withheld', 'd02_score'):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    print(json.dumps(evaluate(args.predictions, args.withheld, args.d02_score), indent=2, allow_nan=False))
