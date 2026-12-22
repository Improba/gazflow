"""Comparer les trajectoires des deux moteurs et isoler la précision du bilan."""
from decimal import Decimal as D, getcontext
from hashlib import sha256
from itertools import zip_longest
import json
from pathlib import Path
import sys

getcontext().prec = 62


def comparer(old, new):
    hashes = [sha256(), sha256()]
    errors = [[], []]
    defects = [D(0), D(0)]
    elapsed = []
    previous = [None, None]
    origins = []
    with old.open("rb") as base, new.open("rb") as test:
        for i, pair in enumerate(zip_longest(base, test)):
            assert None not in pair and not elapsed, (old.name, i)
            left, right = [json.loads(line) for line in pair]
            if i == 0:
                assert left["event"] == "initial" and left["offset_s"] == 86400
                for d in (left, right):
                    d.pop("elapsed_s")
                clock = D(left["offset_s"])
            elif left["event"] == "sample":
                dt = D(left["time_s"]) - clock
                clock = D(left["time_s"])
                assert dt > 0 and left["integrator"] == "implicit_euler"
                exact = dt * (sum(D(v) for v in left["injections"].values())
                              - D(left["station"]["fuel_kg_s"]))
                for j, d in enumerate((left, right)):
                    hashes[j].update(pair[j])
                    errors[j].append(D(d.pop("net_kg")) - exact)
                    defect = d.pop("step_error_kg")
                    cumulative = d.pop("cumulative_error_kg")
                    defects[j] += D(defect)
                    if previous[j] is None:
                        origins.append(cumulative - defect)
                    else:
                        assert previous[j] + defect == cumulative, (old.name, i, j)
                    previous[j] = cumulative
            else:
                assert left["event"] == "complete" and clock == 172800
                assert left["steps"] == len(errors[0])
                for d in (left, right):
                    elapsed.append(d.pop("runtime_s"))
                    d.pop("peak_kib")
            assert left == right, (old.name, i, [k for k in left if left[k] != right.get(k)])
    assert len(elapsed) == 2 and origins[0] == origins[1]
    return dict(steps=len(errors[0]), rejected=left["rejected"],
                samples_sha256=[h.hexdigest() for h in hashes],
                exchange_error=[sum(e) for e in errors],
                abs_sum_exchange_error=[sum(map(abs, e)) for e in errors],
                max_exchange_error=[max(map(abs, e)) for e in errors],
                solver_defect=defects, cumulative_day=[v - origins[0] for v in previous],
                runtime_s=elapsed)


def campagne(old_dir, new_dir):
    report = {}
    for case in "ab":
        for name in ("actual_hold", "actual_quarter"):
            key = case + "/" + name + ".jsonl"
            report[key] = comparer(old_dir/key, new_dir/key)
    return report


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Les assertions sont nécessaires")
    result = campagne(*map(Path, sys.argv[1:]))
    print(json.dumps(result, indent=2, default=float))
