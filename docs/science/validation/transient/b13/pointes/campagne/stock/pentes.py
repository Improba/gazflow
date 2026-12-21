"""Tester une grille locale après chaque changement de pente, sans changer les profils."""
import argparse
from copy import deepcopy
from pathlib import Path
from statistics import median

from stock import DAY, FIELDS, HOUR, difference, dump, fixed, read, require, review, run, sha256


def dates(days):
    offsets = (150, 300, 450, 600, 900)
    return sorted(set(range(600, DAY*days + 1, 600)) |
                  {day*DAY + h*HOUR + t for day in range(days)
                   for h in (0, 12, 18) for t in offsets})


def refine(document):
    doc = deepcopy(document)
    request = doc['request']
    require(request['duration_s'] in (DAY, 7*DAY), 'Horizon inattendu')
    request['output_times_s'] = dates(int(request['duration_s'] // DAY))
    return doc


def compare(expected, response, reference):
    rows = response['result']['accepted_steps']
    ref = {r['time_s']: r for r in reference['result']['accepted_steps']}
    require([r['time_s'] for r in rows] == expected, 'Le calendrier effectif a changé')
    gaps = {key: max((dict(time_s=r['time_s'], **difference(r, ref[r['time_s']], key))
                      for r in rows), key=lambda gap: gap['absolute']) for key in FIELDS}
    return dict(passed=all(gaps[k]['absolute'] <= v for k, v in FIELDS.items()), errors=gaps)


def main(engine, net, source, output):
    network = read(net)
    document = refine(fixed(read(source / 'retenu-in.json'), 600))
    fine = read(source / 'fixe75-out.json')
    require(fine['result']['status'] == 'converged', 'Référence interrompue')
    controls = []
    first = None
    for i in range(4):
        response, meta = run(engine, output, f'pentes-{i}', document)
        checks = review(document, network, response)
        require(checks['complete'] and checks['admissible'], 'Rejeu refusé')
        if first is None:
            first = response
        require(response == first, 'Rejeu non déterministe')
        controls.append(meta)
    result = compare(dates(1), first, fine)
    dump(output / 'pentes.json', dict(engine_sha256=sha256(engine), runs=controls,
         controls=checks, comparison=result, median_s=median(r['cli_seconds'] for r in controls[1:])))
    print(result, flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('engine', 'net', 'source', 'out'):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    main(args.engine.resolve(), args.net, args.source, args.out)
