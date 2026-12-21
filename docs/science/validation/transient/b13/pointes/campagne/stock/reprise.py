"""Replanifier six jours après une pointe de demande imprévue au jour 8."""
import argparse
from math import fsum
from pathlib import Path

from journee import generate
from pilotage.piloter import daily_stock
from quinzaine import check_case, extend
from pentes import compare, dates
from stock import DAY, HOUR, SOURCES, dump, fixed, mass_profiles, read, require

HERE = Path(__file__).resolve().parent
CUTOFF = 8 * DAY


def recover(week, forecast):
    result = forecast['result']
    require(result['status'] == 'converged', 'Projection incomplète')
    require([r['time_s'] for r in result['accepted_steps']] == dates(14), 'Projection incomplète')
    initial = result['summary']['initial']['linepack_kg']['min']['value']
    plan = extend(week, 'prevision_ecart600')
    response = read(HERE / 'pilotage/pilotage.json')['gains_kg_per_kg_s']
    delta = daily_stock(result, initial)
    require(len(delta) == 14, 'Projection incomplète')
    changes = []
    for day, residual in enumerate(delta[8:]):
        delayed = fsum(response[day - previous] * amount for previous, amount in enumerate(changes))
        changes.append((-residual - delayed) / response[0])
    for node in SOURCES:
        for point in mass_profiles(plan['request'])[node]['points']:
            t = point['time_s']
            if t > CUTOFF and t % DAY == 18 * HOUR:
                point['value'] += changes[int((t - CUTOFF) // DAY)]
    return plan


def fine(plan):
    reference = fixed(plan, 150)
    reference['request']['output_times_s'] = list(range(HOUR, 14 * DAY + 1, HOUR))
    return reference


def check_past(before, after):
    expected = [r for r in before['result']['accepted_steps'] if r['time_s'] <= CUTOFF]
    actual = [r for r in after['result']['accepted_steps'] if r['time_s'] <= CUTOFF]
    require([r['time_s'] for r in expected] == dates(8) and expected == actual, 'Historique modifié')
    return len(expected)


def audit(directory, network, proposed):
    records = {}
    for case, document in [('reprise600', proposed), ('reprise150', fine(proposed))]:
        record = check_case(directory, network, case, document)
        record['recovered'] = record['admissible'] and record['stock_violations'] == [8]
        records[case] = record
    fast = read(directory / 'reprise600-out.json')
    count = check_past(read(directory / 'prevision_ecart600-out.json'), fast)
    gaps = compare(dates(14), fast, read(directory / 'reprise150-out.json'))
    return dict(cutoff_s=CUTOFF, identical_steps=count, results=records, comparison=gaps)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('catalogue', type=Path)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--audit', type=Path, metavar='RESEAU_JSON')
    args = parser.parse_args()
    base = generate(args.catalogue, week=True)
    require(read(args.directory / 'prevision_ecart600-in.json') == extend(base, 'prevision_ecart600'),
            'Projection issue d’une autre étude')
    proposed = recover(base, read(args.directory / 'prevision_ecart600-out.json'))
    if args.audit:
        report = audit(args.directory, read(args.audit), proposed)
        dump(args.directory / 'reprise.json', report)
        print({case: row['recovered'] for case, row in report['results'].items()}, report['comparison'])
    else:
        dump(args.directory / 'reprise600-in.json', proposed)
        dump(args.directory / 'reprise150-in.json', fine(proposed))
