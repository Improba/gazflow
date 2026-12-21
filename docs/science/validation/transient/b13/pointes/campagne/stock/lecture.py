"""Publier une sélection d'états, puis contrôler le résultat face aux 2 184 pas."""
import argparse
from copy import deepcopy
from pathlib import Path

from pentes import compare as compare_steps, dates
from stock import DAY, HOUR, dump, read, require, sha256

HERE = Path(__file__).resolve().parent
NETWORK = "8ad00a5844050f5a129b01439edeba835d613c2f136888bf4afab5a3fa87d4b5"
SCHEDULES = [
    "4b294e6d4007ac2ab14e2d2fb5c4475de44bebbfeb42c3d188d53d41b601cff4",
    "f774f8db1203481e3053228176defae52defc0c46dea2290387b61fa509f38f5",
]


def compact(study):
    result = deepcopy(study)
    request = result['request']
    control = request['solver_options']['step_control']
    require(request['duration_s'] == 14 * DAY and request['output_times_s'] == dates(14)
            and not control['adaptive'] and control['max_seconds'] == 600, 'Étude hors protocole')
    # Garder les arrêts imposés autour de chaque changement de pente, puis les heures.
    request['output_mode'] = 'requested'
    request['output_times_s'] = [t for t in dates(14) if t % HOUR == 0
                                 or 0 < t % (6 * HOUR) <= 1200 and (t // HOUR) % 24 in (0, 12, 18)]
    return result


def compare(full, subset, selected):
    reference, result = full['result'], subset['result']
    # Le calendrier des sorties entre dans l'empreinte de la loi de bord.
    # Les deux requêtes complètes sont contrôlées séparément avant le rejeu.
    stamps = [dict(r['model_stamp']) for r in (reference, result)]
    hashes = [stamp.pop('boundaries_sha256') for stamp in stamps]
    require(full['network_sha256'] == subset['network_sha256'] == NETWORK
            and stamps[0] == stamps[1] and hashes == SCHEDULES, 'Provenance différente')
    require(reference['status'] == result['status'] == 'converged'
            and reference['last_accepted_time_s'] == result['last_accepted_time_s'] == 14 * DAY
            and reference['output_mode'] == 'all_steps'
            and reference['accepted_step_count'] == result['accepted_step_count'] == len(dates(14))
            and result['output_mode'] == 'requested', 'Calcul incomplet')
    require(reference['summary']['node_pressure_limits'] == result['summary']['node_pressure_limits'],
            'Bilan de pression différent')
    limits = reference['summary']['node_pressure_limits']
    require(limits['bounded_nodes'] == 135 and limits['violated_steps'] == 0
            and limits['coverage'] == dict(complete=len(dates(14)), missing=0, partial=0),
            'Couverture ou limites de pression hors cible')
    for run in (reference, result):
        residual = run['summary']['residual']
        require(residual['coverage']['complete'] == len(dates(14)) and abs(residual['signed_kg']) <= .001,
                'Bilan de masse incomplet ou hors cible')
    require([step['time_s'] for step in reference['accepted_steps']] == dates(14), 'Référence incomplète')
    gaps = compare_steps(selected, subset, full)
    require(gaps['passed'], 'Écart supérieur aux seuils B13')
    return gaps


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    base = args.directory
    source = base / 'reprise600-in.json'
    require(sha256(source) == read(HERE / 'reprise.json')['results']['reprise600']['input_sha256'],
            'Consignes de reprise différentes')
    request = compact(read(source))
    if args.check:
        require(request == read(base / 'lecture-in.json'), 'Requête modifiée')
        gaps = compare(read(base / 'reprise600-out.json'), read(base / 'lecture-out.json'), request['request']['output_times_s'])
        print(len(request['request']['output_times_s']), 'sorties vérifiées', gaps)
    else:
        dump(base / 'lecture-in.json',request)
