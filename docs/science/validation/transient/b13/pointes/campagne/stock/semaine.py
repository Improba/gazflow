"""Rejeu indépendant des amplitudes retenues, sans nouvelle correction du stock."""
import argparse
from pathlib import Path

from pilotage.piloter import DAYS, daily_diagnostics, pipe_coverage
from stock import DAY, FIELDS, DEFICIT_TOLERANCE, read, fixed, require, run, review, difference, dump, sha256


def simulate(engine, net, source, out):
    inputs = read(source / 'tir-2-in.json')
    report = read(source / 'tir-2-releve.json')
    require(sha256(source / 'tir-2-in.json') == report['run']['input_sha256'], "Consignes différentes")
    network = read(net)
    pipes = [e for e in network['network']['edges'] if e['kind'] == 'pipe']
    trials = []
    data = {}
    for step in (600, 150):
        cmd = fixed(inputs, step)
        response, meta = run(engine, out, f'fixe-{step}', cmd)
        observed = review(cmd, network, response)
        result = response['result']
        require(observed['complete'], 'Semaine interrompue')
        require([r['time_s'] for r in result['accepted_steps']] == list(range(step, DAY*DAYS + 1, step)),
                'Grille incomplète')
        days = daily_diagnostics(result, network, observed['initial_stock_kg'])
        require(len(days) == DAYS, 'Échéance manquante')
        target = all(abs(day['stock_vs_initial_kg']) <= DEFICIT_TOLERANCE for day in days)
        row = dict(step_s=step, days=days, run={**observed, **meta},
                   pipes=pipe_coverage(result, pipes), target_met=target and observed['admissible'])
        trials.append(row)
        dump(out / f'controle-{step}.json', row)
        print(step, observed['admissible'], meta['cli_seconds'], target, flush=True)
        data[step] = {r['time_s']: r for r in result['accepted_steps'] if r['time_s'] % 600 == 0}

    def gaps(period):
        times = [t for t in data[600] if t % period == 0]
        errors = {key: max((dict(time_s=t, **difference(data[600][t], data[150][t], key))
                            for t in times), key=lambda gap: gap['absolute']) for key in FIELDS}
        return dict(count=len(times), errors=errors,
                    passed=all(errors[k]['absolute'] <= v for k, v in FIELDS.items()))

    dump(out / 'semaine.json', dict(engine_sha256=sha256(engine), trials=trials,
                                    hourly=gaps(3600), common=gaps(600)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('engine', 'net', 'source', 'out'):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    simulate(args.engine.resolve(), args.net, args.source, args.out)
