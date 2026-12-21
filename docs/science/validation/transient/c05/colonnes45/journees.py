"""Read four echelle40 exports in run order and audit each trajectory."""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "pilotage42"))
from stocks import compare, read


def review(paths):
    if len(paths) != 4:
        raise ValueError("Quatre journées attendues")
    target = read(HERE.parent / "pilotage42/stocks.json")
    results = []
    for path in paths:
        doc = read(path)
        if compare(doc) != target:
            raise ValueError(f"{path} écart aux 325 observations ou aux stocks")
        day = doc["day"]
        results.append(dict(elapsed_s=day["elapsed_s"], peak_rss_kib=day["peak_rss_kib"]))
    ratios = [1 - results[i]["elapsed_s"] / results[j]["elapsed_s"]
              for i, j in [(0, 1), (3, 2)]]
    return dict(order=["apres", "avant", "avant", "apres"], runs=results,
                reduction_percent=[100 * x for x in ratios],
                normalized_sha256=target["normalized_sha256"])


if __name__ == "__main__":
    print(json.dumps(review(list(map(Path, sys.argv[1:]))), indent=2, allow_nan=False))
