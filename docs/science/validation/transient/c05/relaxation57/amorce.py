"""Localiser les différences stationnaires entre deux amorces pour la nomination 1590."""
import json
import math
from pathlib import Path
import sys

from controler import MANIFEST, REFERENCE, check, digest, fingerprint, prior, value


def estimate(links, result):
    masses = {}
    check(len(result["pipe_density"]) == 3537, "conduites")
    for key, densities in result["pipe_density"].items():
        pipe = links[key]
        volume = (math.pi * (value(pipe, "diameter", "mm") / 2000) ** 2
                  * value(pipe, "length", "km") * 1000)
        check(densities and all(math.isfinite(x) and x > 0 for x in densities), "densités")
        masses[key] = volume * math.fsum(densities) / len(densities)
    return masses


def compare(archive, reference, replay):
    ref = MANIFEST["1590"]
    network = prior.load(archive)
    starts = []
    for folder, seed, name in [(reference, "composition56_seed", "i1590-res.json"),
                               (replay, "seed", "j1590-300-isothermal.json")]:
        check(digest(folder / "i1590.json") == ref["commands"]
              and digest(folder / "i1590-seed.json") == ref[seed], "départ")
        doc = json.loads((folder / name).read_bytes())
        check(fingerprint(doc["conditions"]) == ref["conditions"], "commande")
        check(prior.stationary(archive, network, "1590", doc)["technical_pass"], "stationnaire")
        starts.append(doc["result"])
    a, b = starts
    x, y = [estimate(network[1], r) for r in starts]
    difference = {k: x[k] - y[k] for k in x}
    largest = sorted(difference, key=lambda k: abs(difference[k]), reverse=True)[:3]
    published = REFERENCE["1590"]["grids_s"]["predicted"]["300"]["initial_mass_kg"]
    return dict(direction="composition56 minus archive25",
                max_pressure_difference_pa=max(abs(v - b["p"][k]) for k, v in a["p"].items()),
                max_flow_difference_kg_s=max(abs(v - b["flow"][k]) for k, v in a["flow"].items()),
                transient_opening_difference_kg=published - doc["day"]["initial_mass_kg"],
                stationary_volume_times_density_difference_kg=math.fsum(difference.values()),
                largest=[dict(pipe=k, estimated_difference_kg=difference[k],
                              flows_kg_s=[r["flow"][k] for r in starts]) for k in largest])


if __name__ == "__main__":
    print(json.dumps(compare(*map(Path, sys.argv[1:])), indent=2, allow_nan=False))
