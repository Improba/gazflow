"""Relecture exacte de la dernière composante observée autour de sink_666."""
from ast import literal_eval
from fractions import Fraction
import json
from pathlib import Path
import sys


def solve(rows):
    """Élimination rationnelle, résultat indéfini pour une matrice singulière."""
    for k in range(len(rows)):
        pivot = next((i for i in range(k, len(rows)) if rows[i][k]), None)
        if pivot is None:
            return None
        rows[k], rows[pivot] = rows[pivot], rows[k]
        lead = rows[k] = [v / rows[k][k] for v in rows[k]]
        for i, row in enumerate(rows):
            if i != k and row[k]:
                rows[i] = [v - row[k] * q for v, q in zip(row, lead)]
    return [r[-1] for r in rows]


def check(value, why):
    if not value:
        raise ValueError(why)


def block(nodes, edges):
    index = {name: i for i, (name, *_rest) in enumerate(nodes)}
    check(len(index) == len(nodes) > 1 and all(n[-1] == 0 for n in nodes), "Source locale")
    (upstream, entry, rate, incoming, weight), = [e for e in edges if e[0] not in index]
    check(rate > 0 and entry in index, "Entrée non unique")
    for reverse in [False, True]:
        seen = {"sink_666"}
        for _ in index:
            for a, b, *_ in edges:
                if reverse:
                    a, b = b, a
                if a in seen and b in index:
                    seen.add(b)
        check(seen == set(index), "Bloc non fortement connexe")
    n = len(index)
    raw = [[Fraction(0)] * (n + 1) for _ in index]
    scaled = [r[:] for r in raw]
    for i in range(n):
        scaled[i][i] = Fraction(1)
    for a, b, q, total, ratio in edges:
        if b not in index:
            continue
        i = index[b]
        check(total == nodes[i][1] and q > 0 and ratio == q / total, "Coefficient")
        raw[i][i] += Fraction(q)
        for matrix, value in [(raw, q), (scaled, ratio)]:
            if a == upstream:
                matrix[i][-1] += Fraction(value)
            else:
                matrix[i][index[a]] -= Fraction(value)
    check(solve(raw) == [1] * n, "Solution physique non constante")
    result = solve(scaled)
    return dict(size=n, upstream=upstream, entry=entry, flow_kg_s=rate,
                entry_total_kg_s=incoming, inlet_weight=weight,
                exact_response=1, rounded_matrix_response=(
                    None if result is None else float(result[index["sink_666"]])))


def report(folder):
    result = {}
    for offset in (-20000, -22500, -45000):
        data = (folder / f"probe{offset}.log").read_text().splitlines()
        probes = [x[6:] for x in data if x.startswith("MIX50 ")]
        nodes, edges = probes[-1].split("] [")
        nodes = literal_eval(nodes + "]")
        edges = literal_eval("[" + edges)
        sample = block(nodes, edges)
        state = json.loads((folder / f"probe{offset}.json").read_text())
        result[offset] = dict(sample, nodes=nodes, edges=edges, iteration=len(probes),
                              reason=state.get("refusal", {}).get("reason"))
    return result


if __name__ == "__main__":
    print(json.dumps(report(Path(sys.argv[1])), indent=2, allow_nan=False))
