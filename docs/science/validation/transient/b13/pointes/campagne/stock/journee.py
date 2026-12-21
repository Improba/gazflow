"""Reconstituer la journée témoin avec recharge à partir du catalogue local."""
from pathlib import Path
import argparse
import runpy
import xml.etree.ElementTree as ET

from pentes import refine
from stock import dump, fixed, read, require, sha256, variant

HERE = Path(__file__).resolve().parent
NETWORK = 'bdc83a37183a2bb737b5799951f74ce429d0d1fb64ddaff88ca28546c6f058e7'
NOMINATION = 'e8055a42be241aa2eae469d290ff920060049ee4a6d96722831079190a78f057'


def generate(catalogue, week=False, uniform=False):
    network = catalogue / 'GasLib-135.net'
    nomination = catalogue / 'GasLib-135.scn'
    require(sha256(network) == NETWORK and sha256(nomination) == NOMINATION, 'Version GasLib inattendue')
    d14 = runpy.run_path(str(HERE.parent / 'preparer_d14.py'))
    root = ET.parse(network)
    kinds = {'source': 'entry', 'sink': 'exit', 'innode': 'internal',
             'compressorStation': 'compressor_station', 'pipe': 'pipe'}

    def items(tag):
        return [dict(id=node.attrib['id'], kind=kinds[node.tag.split('}')[-1]])
                for node in root.find('{*}' + tag)]

    edges = items('connections')
    record = dict(input_hashes={'GasLib-135.scn': NOMINATION}, nomination='nomination_1',
                  pressure_boundaries={'source_1': 6000000.0}, mass_boundaries=104,
                  reference_density_kg_m3=0.7174442220849301,
                  station_commands={e['id']: dict(command='forced_bypass')
                                    for e in edges if e['kind'] == 'compressor_station'},
                  bypass_directions={}, closed_elements=[], regulation_commands={},
                  conditions_hash='b3dcfda7d31c61c6d772ab049a0ac9cc1fc9a006c674fa91c0c21e0c26f0da76')
    conditions, _ = d14['conditions'](nomination, record, dict(network=dict(nodes=items('nodes'), edges=edges)))
    conditions['pressure_pa_abs']['source_1'] = 5300000.0
    results = read(HERE / 'resultats.json')
    document = d14['make'](results['provenance']['network_sha256'], conditions, 1.10, 'all_steps')
    document['request']['gerg_isothermal_table'] = True
    selected = results['selected']
    daily = variant(document, selected['amplitude_kg_s'])
    if week:
        from pilotage.piloter import programme
        series = read(HERE / 'pilotage/pilotage.json')
        schedule, = (r for r in series['attempts'] if r['label'] == 'tir-2')
        confirmation, = (r for r in series['attempts'] if r['label'] == 'confirmation900')
        require(schedule['target_met'] and confirmation['target_met']
                and schedule['amplitudes_kg_s'] == confirmation['amplitudes_kg_s'],
                'Programme hebdomadaire non confirmé')
        daily = programme(daily, schedule['amplitudes_kg_s'], selected['sources'], selected['shape'])
    grid = fixed(daily, 600)
    return grid if uniform else refine(grid)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('catalogue', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--semaine', action='store_true', help='sept injections ajustées en continu')
    parser.add_argument('--uniforme', action='store_true', help='témoin à pas fixe pour comparaison')
    args = parser.parse_args()
    dump(args.output, generate(args.catalogue, args.semaine, args.uniforme))
