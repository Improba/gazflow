import json
import sys

from comparaison import check, collect, data
from lecture import lignes
from ports import inputs, score

if __name__ == "__main__":
    data()
    for i in [1, 2]:
        cover = dict(lignes(i, 0))
        for k in (1, 4):
            check(
                cover[13 + k]["G"] == "Papay" and cover[13 + k]["B"] == f"Case_{k}",
                "loi",
            )
    cases = {k: collect(k) for k in (1, 4)}
    check(cases[1]["ANM3"].keys() == cases[4]["ANM3"].keys(), "conduites")
    if len(sys.argv) == 1:
        for x in inputs(cases):
            print(json.dumps(x, allow_nan=False))
    else:
        print(json.dumps(score(cases, sys.argv[1], 1, [4]), allow_nan=False, indent=2))
