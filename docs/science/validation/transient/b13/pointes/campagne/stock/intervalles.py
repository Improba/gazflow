"""Contrôle additionnel aux dates communes entre deux parutions horaires."""
from pathlib import Path
import argparse

from stock import DAY, FIELDS, difference, dump, read, require, sha256


def inspect(slow, fast, step):
    def series(document, seconds):
        result = document["result"]
        require(result["status"] == "converged", "Calcul interrompu")
        rows = result["accepted_steps"]
        require([r["time_s"] for r in rows] == list(range(seconds, DAY + 1, seconds)), "Grille inattendue")
        return {r["time_s"]: r for r in rows}
    for key in ["network_sha256", "boundaries_sha256", "model_options", "eos_evaluation"]:
        require(slow["result"]["model_stamp"][key] == fast["result"]["model_stamp"][key], key)
    ref = series(slow, 75)
    candidate = series(fast, step)
    require(not candidate.keys() - ref.keys(), "Instants absents")
    errors = {key: max((dict(time_s=t, **difference(row, ref[t], key))
                        for t, row in candidate.items()), key=lambda gap: gap['absolute'])
              for key in FIELDS}
    def lowest(items):
        row = min(items.values(), key=lambda item: item['linepack_kg'])
        return dict(kg=row['linepack_kg'], time_s=row['time_s'])
    return dict(count=len(candidate), passed=all(errors[k]['absolute'] <= v for k, v in FIELDS.items()),
                errors=errors, fine_min=lowest(ref), candidate_min=lowest(candidate))


def check(source, output):
    fine = source / 'fixe75-out.json'
    require(sha256(fine) == read(source / 'resultats.json')['runs']['fixed75']['output_sha256'], 'référence')
    slow = read(fine)
    cases = read(output / 'grilles.json')['records']
    results = {}
    for case in cases:
        step = case['step_s']
        if step in results or step % 75:
            continue
        path = output / (case['name'] + '-out.json')
        require(sha256(path) == case['output_sha256'], case['name'])
        results[step] = inspect(slow, read(path), step)
    dump(output / 'intervalles.json', results)
    print(results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    check(args.source, args.output)
