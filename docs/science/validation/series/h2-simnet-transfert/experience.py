"""Prépare, prédit et note un transfert de débit masqué sur deux simulations H₂-SimNet."""

import argparse
import csv
from decimal import Decimal
from hashlib import file_digest
import io
import json
import math
from pathlib import Path
import statistics
from time import perf_counter
from zipfile import ZipFile

from audit_simnet import ARCHIVE_SHA256, NOMINAL, audit


HERE = Path(__file__).resolve().parent
STEPS_MS = {'center': 800, 'up': 900}
COUNTS = {'center': 25_001, 'up': 22_223}
START_BAND_MS = 12_000_000
ATMOSPHERE_MPA = 0.101325
GAMMA = 1.4
COVERAGE_MIN = 0.90
MAX_ERROR = 0.5
COLUMNS = ['Timestamp', *(f'PS{i}' for i in range(1, 11)), *(f'MFS{i}' for i in range(1, 4))]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open('rb') as handle:
        return file_digest(handle, 'sha256').hexdigest()


def freeze():
    files = HERE / 'protocole.sha256'
    for line in files.read_text().splitlines():
        expected, name = line.split()
        require(digest(HERE / name) == expected, f'Source modifiée : {name}')
    return digest(files)


def read(path):
    return json.loads(path.read_text())


def write(path, value):
    with path.open('x') as out:
        print(json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(',', ':')), file=out)


def trace(archive):
    evidence = audit(archive)
    models = evidence['scenarios']
    require(evidence['launcher_solver'] == 'ode14x' and evidence['launcher_steps_s'] == ['0.9', '0.8', '0.9'],
            'Configuration inattendue du lanceur')
    for scenario, record in models.items():
        model = record['model']
        flow, pressure = (model['channels'][name] for name in ('MFS3', 'PS1'))
        require((flow['sensor'], flow['unit']) == ('218', 'inherit')
                and flow['gas_connections_left'] == ['213#rconn:1']
                and flow['gas_connections_right'] == ['200#lconn:1'], f'Routage MFS3 différent : {scenario}')
        require(pressure['sensor'] == '50' and pressure['unit'] == 'MPa'
                and pressure['reference'].endswith('.absolute')
                and '213#lconn:1' in pressure['gas_connections_left'], f'Routage PS1 différent : {scenario}')
        blocks = model['physical_blocks']
        reservoir = blocks['200']
        require(reservoir['pressure_spec'].endswith('.atmospheric')
                and reservoir['reservoir_pressure_unit'] == 'MPa'
                and float(reservoir['reservoir_pressure']) == ATMOSPHERE_MPA, 'Réservoir différent')
        upstream = '221#rconn:1' if scenario == 'center' else '49#rconn:1'
        require(any({'453#lconn:1', upstream} <= set(line) for line in model['physical_lines']),
                f'Branchement de la décharge différent : {scenario}')
        require(record['exporter_header'] == COLUMNS, f'Export différent : {scenario}')
    require(models['center']['model']['physical_blocks']['213'] == models['up']['model']['physical_blocks']['213'],
            'Paramètres de la restriction G3 différents')
    return evidence


def member(source, scenario):
    filename = f'normality_gest_{scenario}.csv'
    primary = NOMINAL + filename
    duplicate = NOMINAL.removesuffix('normality_datasets/') + filename
    copies = sorted((entry for entry in source.infolist() if entry.filename in {primary, duplicate}),
                    key=lambda entry: entry.header_offset)
    require(len(copies) == 2 and [copy.filename for copy in copies] == [primary, duplicate]
            and (copies[0].CRC, copies[0].file_size) == (copies[1].CRC, copies[1].file_size),
            f'Entrées dupliquées incompatibles : {scenario}')
    return copies[0]


def csv_projection(handle, step_ms, count, include_target):
    rows = csv.reader(handle, strict=True)
    require(next(rows, None) == COLUMNS, 'En-tête de CSV brut inattendu')
    visible, truth = [], []
    for index, row in enumerate(rows):
        require(len(row) == len(COLUMNS), f'Largeur de ligne invalide : {index}')
        time_ms = index * step_ms
        require(Decimal(row[0]) * 1000 == time_ms, f'Horloge irrégulière : {index}')
        pressure = float(row[1])
        require(math.isfinite(pressure) and pressure > 0, f'Pression invalide : {index}')
        visible.append([time_ms, pressure])
        if include_target:
            target = float(row[-1])
            require(math.isfinite(target), f'Débit invalide : {index}')
            truth.append([time_ms, target])
    require(len(visible) == count, 'Série incomplète')
    return visible, truth


def project(source, scenario, include_target):
    with io.TextIOWrapper(source.open(member(source, scenario)), encoding='utf-8-sig', newline='') as handle:
        return csv_projection(handle, STEPS_MS[scenario], COUNTS[scenario], include_target)


def prepare(archive, directory):
    frozen = freeze()
    provenance = trace(archive)
    with ZipFile(archive) as source:
        center, response = project(source, 'center', include_target=True)
        up, _ = project(source, 'up', include_target=False)
    directory.mkdir()
    write(directory / 'center.json', [[t, p, q] for (t, p), (_, q) in zip(center, response, strict=True)])
    write(directory / 'up.json', up)
    write(directory / 'manifest.json', {'protocole_sha256': frozen, 'archive_sha256': provenance['archive_sha256'],
                                       'inputs': {name: digest(directory / name) for name in ('center.json', 'up.json')}})
    return digest(directory / 'manifest.json')


def flow_shape(pressure):
    high, low = max(pressure, ATMOSPHERE_MPA), min(pressure, ATMOSPHERE_MPA)
    critical = (2 / (GAMMA + 1)) ** (GAMMA / (GAMMA - 1))
    ratio = max(low / high, critical)
    shape = high * math.sqrt(2 * GAMMA / (GAMMA - 1)
                             * (ratio ** (2 / GAMMA) - ratio ** ((GAMMA + 1) / GAMMA)))
    return math.copysign(shape, pressure - ATMOSPHERE_MPA)


def quantile(values, fraction, conformal=False):
    ordered = sorted(values)
    require(bool(ordered), 'Quantile sans données')
    rank = math.ceil(fraction * (len(ordered) + int(conformal)))
    return ordered[min(rank, len(ordered)) - 1]


def predict(center, up):
    start = perf_counter()
    train = [(pressure, target) for time_ms, pressure, target in center if time_ms < START_BAND_MS]
    band = [(pressure, target) for time_ms, pressure, target in center if time_ms >= START_BAND_MS]
    shape = [(flow_shape(pressure), target) for pressure, target in train]
    numerator = math.fsum(x * q for x, q in shape)
    denominator = math.fsum(x * x for x, _ in shape)
    require(numerator > 0 and denominator > 0, 'Conductance positive non identifiable dans center')
    factor = numerator / denominator
    width = quantile((abs(factor * flow_shape(p) - q) for p, q in band), .95, conformal=True)
    minimum, maximum = min(p for p, _ in train), max(p for p, _ in train)
    rows = [[t, factor * flow_shape(p), not minimum <= p <= maximum] for t, p in up]
    return {'train_count': len(train), 'band_count': len(band), 'factor': factor, 'half_width_kg_s': width,
            'train_pressure_mpa': [minimum, maximum], 'freshness_ms': 0,
            'predictions': rows, 'wall_s': perf_counter() - start}


def seal(directory, manifest_hash):
    manifest_file = directory / 'manifest.json'
    require(digest(manifest_file) == manifest_hash, 'Manifeste modifié')
    manifest = read(manifest_file)
    require(manifest['protocole_sha256'] == freeze() and manifest['archive_sha256'] == ARCHIVE_SHA256,
            'Protocole ou archive différents')
    for name in ('center.json', 'up.json'):
        require(digest(directory / name) == manifest['inputs'][name], f'Projection modifiée : {name}')
    result = {'manifest_sha256': manifest_hash, 'predictions_sha256': digest(directory / 'predictions.json')}
    write(directory / 'commit.json', result)
    return digest(directory / 'commit.json')


def stats(rows, baseline, width):
    if not rows:
        return {'count': 0}
    errors = [predicted - actual for _, predicted, actual, _ in rows]
    absolute = [abs(error) for error in errors]
    covered = sum(error <= width for error in absolute)
    return {'count': len(rows), 'mae_kg_s': statistics.fmean(absolute),
            'p95_kg_s': quantile(absolute, .95), 'max_abs_kg_s': max(absolute),
            'time_of_max_error_ms': rows[absolute.index(max(absolute))][0],
            'bias_kg_s': statistics.fmean(errors),
            'persistence_mae_kg_s': statistics.fmean(abs(baseline - q) for _, _, q, _ in rows),
            'covered_count': covered, 'coverage': covered / len(rows),
            'outside_train': sum(outside for _, _, _, outside in rows)}


def evaluate(predictions, target, center):
    width = predictions['half_width_kg_s']
    require(math.isfinite(width) and width >= 0, 'Intervalle invalide')
    rows = []
    for (time_ms, predicted, outside), (truth_ms, actual) in zip(predictions['predictions'], target, strict=True):
        require(time_ms == truth_ms and math.isfinite(predicted) and isinstance(outside, bool),
                'Prédiction incompatible avec la grille')
        rows.append((time_ms, predicted, actual, outside))
    baseline = center[-1][2]
    peak = quantile((abs(q) for _, q in target), .90)
    ext_peak = quantile((abs(q) for _, _, q in center), .90)
    glob = stats(rows, baseline, width)
    peaks = stats([row for row in rows if abs(row[2]) >= peak], baseline, width)
    external = stats([row for row in rows if abs(row[2]) >= ext_peak], baseline, width)
    top = max(rows, key=lambda row: abs(row[2]))
    checks = {'global_mae': glob['mae_kg_s'] < glob['persistence_mae_kg_s'],
              'peak_mae': peaks['mae_kg_s'] < peaks['persistence_mae_kg_s'],
              'max_abs_kg_s': glob['max_abs_kg_s'] <= MAX_ERROR,
              'global_coverage': glob['coverage'] >= COVERAGE_MIN,
              'peak_coverage': peaks['coverage'] >= COVERAGE_MIN}
    return {'passed': all(checks.values()), 'checks': checks, 'reference_persistence_kg_s': baseline,
            'global': glob, 'peaks': {'absolute_threshold_kg_s': peak, **peaks},
            'peaks_center_threshold': {'absolute_threshold_kg_s': ext_peak, **external},
            'top_absolute_flow': dict(zip(('time_ms', 'predicted_kg_s', 'reference_kg_s', 'outside_train'), top))}


def score(archive, directory, commit_hash):
    commit_path, manifest_path = (directory / name for name in ('commit.json', 'manifest.json'))
    require(digest(commit_path) == commit_hash, 'Scellement modifié')
    commit = read(commit_path)
    require(digest(manifest_path) == commit['manifest_sha256'], 'Manifeste modifié')
    manifest = read(manifest_path)
    require(manifest['protocole_sha256'] == freeze(), 'Protocole différent')
    require(digest(archive) == manifest['archive_sha256'] == ARCHIVE_SHA256, 'Archive différente')
    for name, expected in {**manifest['inputs'], 'predictions.json': commit['predictions_sha256']}.items():
        require(digest(directory / name) == expected, f'Pièce modifiée : {name}')
    up = read(directory / 'up.json')
    predictions = read(directory / 'predictions.json')
    with ZipFile(archive) as source:
        regenerated, target = project(source, 'up', include_target=True)
    require(regenerated == up, 'Projection de réserve différente')
    result = evaluate(predictions, target, read(directory / 'center.json'))
    return {'seal_sha256': commit_hash, 'protocole_sha256': manifest['protocole_sha256'],
            'archive_sha256': ARCHIVE_SHA256, 'manifest_sha256': commit['manifest_sha256'],
            'train_case': 'center', 'holdout_case': 'up', 'target': 'MFS3', 'sensor': 'PS1',
            'holdout_time_ms': [up[0][0], up[-1][0]],
            'predictor': {key: value for key, value in predictions.items() if key != 'predictions'}, **result}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    stages = parser.add_subparsers(dest='stage', required=True)
    for stage in ('prepare', 'commit', 'score'):
        sub = stages.add_parser(stage)
        sub.add_argument('directory', type=Path)
        if stage in ('prepare', 'score'):
            sub.add_argument('archive', type=Path)
        if stage in ('commit', 'score'):
            sub.add_argument('sha256')
    estimate = stages.add_parser('predict')
    estimate.add_argument('center', type=Path)
    estimate.add_argument('up', type=Path)
    args = parser.parse_args()
    if args.stage == 'prepare':
        print(prepare(args.archive, args.directory))
    elif args.stage == 'predict':
        print(json.dumps(predict(read(args.center), read(args.up)), allow_nan=False))
    elif args.stage == 'commit':
        print(seal(args.directory, args.sha256))
    else:
        report = score(args.archive, args.directory, args.sha256)
        print(json.dumps(report, indent=2, allow_nan=False))
        return 0 if report['passed'] else 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
