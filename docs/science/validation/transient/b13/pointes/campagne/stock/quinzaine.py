"""Tester trois prolongements d'une semaine sans réinitialiser le réseau."""
import argparse
from copy import deepcopy
from pathlib import Path

from journee import generate
from pentes import compare, dates
from pilotage.piloter import daily_diagnostics, pipe_coverage
from stock import (DAY, DEFICIT_TOLERANCE, FIELDS, HOUR, SOURCES, dump, fixed, knots,
                   mass_profiles, read, require, review, sha256)

CASES = ('cycle600', 'maintien600', 'prevision600', 'prevision150', 'prevision_ecart600')


def extend(week, case):
    require(case in CASES, 'Scénario inconnu')
    document = deepcopy(week)
    request = document['request']
    require(request['duration_s'] == 7 * DAY and request['output_times_s'] == dates(7),
            'Première semaine incomplète')
    request['duration_s'] = 14 * DAY
    request['output_times_s'] = dates(14)
    for group in request['boundary_profiles'].values():
        for profile in group.values():
            points = knots(profile)
            require(points[0] == (0, points[-1][1]) and points[-1][0] == 7 * DAY,
                    'Raccord de semaine discontinu')
            for d in range(7, 14):
                source = d - 7 if case == 'cycle600' else 6
                require((source * DAY, points[-1][1]) in points, 'Raccord quotidien discontinu')
                profile['points'].extend(dict(time_s=t + (d - source) * DAY, value=v)
                                         for t, v in points if source * DAY < t <= (source + 1) * DAY)

    if case.startswith('prevision'):
        for source in SOURCES:
            peaks = [p for p in mass_profiles(request)[source]['points'] if p['time_s'] % DAY == 18 * HOUR]
            require(len(peaks) == 14, 'Sommets incomplets')
            a, b, c = (p['value'] for p in peaks[4:7])
            require(0 < c - b < b - a, 'Accroissements non amortis')
            ratio = (c - b) / (b - a)
            for k in range(7, 14):
                peaks[k]['value'] = peaks[k - 1]['value'] + (c - b) * ratio ** (k - 6)
    if case == 'prevision_ecart600':
        # Une seule pointe non anticipée. Les injections restent celles de la prévision.
        demands = [p for p in mass_profiles(request).values() if p['points'][0]['value'] < 0]
        require(len(demands) == 99, 'Périmètre des soutirages différent')
        for profile in demands:
            peak, = (p for p in profile['points'] if p['time_s'] == 7 * DAY + 12 * HOUR)
            peak['value'] += 0.001 * profile['points'][0]['value']
    if case == 'prevision150':
        request['output_times_s'] = list(range(HOUR, 14 * DAY + 1, HOUR))
        return fixed(document, 150)
    return document


def check_case(directory, network, case, expected_document):
    study = directory / (case + '-in.json')
    raw = directory / (case + '-out.json')
    document = read(study)
    require(document == expected_document, 'Programme différent')
    response = read(raw)
    record = review(document, network, response)
    result = response['result']
    expected = list(range(150, 14 * DAY + 1, 150)) if case.endswith('150') else dates(14)
    require(record['complete'] and [r['time_s'] for r in result['accepted_steps']] == expected,
            'Chronologie incomplète')
    days = daily_diagnostics(result, network, record['initial_stock_kg'])
    pipes = pipe_coverage(result, [e for e in network['network']['edges'] if e['kind'] == 'pipe'])
    eligible = (record['admissible'] and pipes['pressure_margin_pa'] >= 0 and pipes['flow_margin_kg_s'] >= 0
                and all(d['station_violations'] == 0 for d in days))
    violations = [d['day'] for d in days if abs(d['stock_vs_initial_kg']) > DEFICIT_TOLERANCE]
    return dict(input_sha256=sha256(study), output_sha256=sha256(raw), days=days, steps=len(expected),
                admissible=eligible, stock_violations=violations, target_met=eligible and not violations,
                max_delivery_gap_kg_s=record['max_delivery_gap_kg_s'], balance_kg=record['final_balance_kg'],
                pipe_pressure_margin_pa=pipes['pressure_margin_pa'], pipe_flow_margin_kg_s=pipes['flow_margin_kg_s'])


def audit(directory, network, week):
    results = {case: check_case(directory, network, case, extend(week, case)) for case in CASES}
    require(all(results[case]['days'][:7] == results['cycle600']['days'][:7] for case in CASES if case.endswith('600')),
            'Les sept premiers bilans diffèrent')
    gaps = compare(dates(14), read(directory / 'prevision600-out.json'), read(directory / 'prevision150-out.json'))
    return dict(stock_limit_kg=DEFICIT_TOLERANCE, criteria=FIELDS, results=results, comparison=gaps)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('catalogue', type=Path)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--audit', type=Path, metavar='RESEAU_JSON')
    args = parser.parse_args()
    base = generate(args.catalogue, week=True)
    if args.audit:
        report = audit(args.directory, read(args.audit), base)
        dump(args.directory / 'quinzaine.json', report)
        print({case: row['target_met'] for case, row in report['results'].items()}, report['comparison'])
    else:
        for name in CASES:
            dump(args.directory / (name + '-in.json'), extend(base, name))
