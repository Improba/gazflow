"""Comparer le coût de quatre grilles fixes à service et contrôle horaire constants."""
import argparse
from pathlib import Path
from statistics import median

from stock import DEFICIT_TOLERANCE, compare, dump, fixed, read, require, review, run, sha256


def main(engine, network, reference, output):
    output.mkdir(exist_ok=True)
    metadata = read(reference / 'resultats.json')
    for key, path in [('adaptive', 'retenu-in.json'), ('fixed75', 'fixe75-out.json')]:
        field = 'input_sha256' if key == 'adaptive' else 'output_sha256'
        require(sha256(reference / path) == metadata['runs'][key][field], path)
    require(sha256(engine) == metadata['provenance']['engine_sha256'], 'binaire')
    base = read(reference / 'retenu-in.json')
    fine = read(reference / 'fixe75-out.json')['result']['accepted_steps']
    net = read(network)
    records = []

    def measure(step, name):
        document = fixed(base, step)
        response, meta = run(engine, output, name, document)
        controls = review(document, net, response)
        gaps = compare(response['result']['accepted_steps'], fine, 1) if controls['complete'] else None
        ok = (meta['code'] == 0 and controls['admissible'] and gaps['passed']
              and abs(controls['delta_stock_kg']) <= DEFICIT_TOLERANCE)
        records.append(dict(name=name, step_s=step, ok=ok, b13=gaps, controls=controls, **meta))
        print(name, ok, meta['cli_seconds'], gaps, flush=True)
        return response

    candidates = {}
    for step in (300, 360, 450, 600):
        response = measure(step, f'initial-{step}')
        if records[-1]['ok']:
            candidates[step] = response
    # Choix avant chronométrage répété, indépendant du bruit des durées.
    selected = max(candidates, default=None)
    typical = None
    if selected:
        for index in range(3):
            again = measure(selected, f'confirmation-{index}')
            require(again == candidates[selected] and records[-1]['ok'], 'résultat instable')
        typical = median(r['cli_seconds'] for r in records[-3:])
    dump(output / 'grilles.json', dict(engine_sha256=sha256(engine), records=records,
                                       selected_s=selected, median_cli_s=typical))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('engine', 'network', 'reference', 'output'):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    main(args.engine.resolve(), args.network, args.reference, args.output)
