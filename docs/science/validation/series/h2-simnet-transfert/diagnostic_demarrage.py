"""Décrit les dépassements durant la première minute sur le calcul déjà scellé."""

import argparse
import json
from pathlib import Path
from zipfile import ZipFile

from experience import MAX_ERROR, project, read, require, score


STARTUP_END_MS = 60_000


def describe(archive, directory, commit):
    report = score(archive, directory, commit)
    predictions = read(directory / 'predictions.json')['predictions']
    with ZipFile(archive) as source:
        _, target = project(source, 'up', include_target=True)
    exceeded = []
    for (time_ms, value, _), (reference_ms, reference) in zip(predictions, target, strict=True):
        require(time_ms == reference_ms, 'Grilles incompatibles')
        if abs(value - reference) > MAX_ERROR:
            exceeded.append(time_ms)
    first_minute = sum(time < STARTUP_END_MS for time in exceeded)
    return {'seal_sha256': commit, 'passed': report['passed'], 'threshold_kg_s': MAX_ERROR,
            'startup_end_ms_exclusive': STARTUP_END_MS,
            'startup_samples': sum(time < STARTUP_END_MS for time, _ in target),
            'excess_startup': first_minute, 'excess_after_startup': len(exceeded) - first_minute,
            'first_excess_ms': exceeded[0] if exceeded else None,
            'last_excess_ms': exceeded[-1] if exceeded else None}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('archive', type=Path)
    parser.add_argument('commit')
    args = parser.parse_args()
    print(json.dumps(describe(args.archive, args.directory, args.commit), indent=2))
