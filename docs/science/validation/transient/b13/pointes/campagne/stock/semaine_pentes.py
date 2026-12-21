"""Appliquer la grille de la première journée à la semaine sans la réajuster."""
from pathlib import Path
import argparse

from pilotage.piloter import DAYS, daily_diagnostics, pipe_coverage
from pentes import compare, dates, refine
from stock import DEFICIT_TOLERANCE, read, require, run, review, dump, sha256


def launch(engine, net, results):
    document = refine(read(results / 'fixe-600-in.json'))
    network = read(net)
    pipes = [e for e in network['network']['edges'] if e['kind'] == 'pipe']
    response, meta = run(engine, results, 'pentes', document)
    observed = review(document, network, response)
    require(observed['complete'], 'Semaine interrompue')
    result = response['result']
    days = daily_diagnostics(result, network, observed['initial_stock_kg'])
    require(len(days) == DAYS, 'Échéance manquante')
    bounds = pipe_coverage(result, pipes)
    target = (all(abs(day['stock_vs_initial_kg']) <= DEFICIT_TOLERANCE for day in days)
              and bounds['pressure_margin_pa'] >= 0 and bounds['flow_margin_kg_s'] >= 0)
    dump(results / 'controle-pentes.json', dict(engine_sha256=sha256(engine), days=days,
         run={**observed, **meta}, pipes=bounds, target_met=target and observed['admissible']))
    print(meta['cli_seconds'], target)


def verify(results):
    record = read(results / 'controle-pentes.json')
    ref = read(results / 'controle-150.json')
    fine = results / 'fixe-150-out.json'
    candidate = results / 'pentes-out.json'
    require(sha256(fine) == ref['run']['output_sha256'] and
            sha256(candidate) == record['run']['output_sha256'], 'Trajectoire modifiée')
    require(read(results / 'pentes-in.json') == refine(read(results / 'fixe-600-in.json')),
            'Grille différente')
    slow = read(fine)
    expected = refine(read(results / 'fixe-150-in.json'))
    expected['request']['solver_options']['step_control']['max_seconds'] = 600
    require(expected == read(results / 'pentes-in.json'), 'Scénarios différents')
    record['comparison'] = compare(dates(DAYS), read(candidate), slow)
    print(record['comparison'])
    dump(results / 'semaine-pentes.json', record)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('results', type=Path)
    parser.add_argument('--engine', type=Path)
    parser.add_argument('--network', type=Path)
    args = parser.parse_args()
    if args.engine and args.network:
        launch(args.engine.resolve(), args.network, args.results)
    elif not args.engine and not args.network:
        verify(args.results)
    else:
        parser.error('Préciser le réseau et le moteur ensemble')
