"""Upper limit on 24 h withdrawals from the isolated GasLib-4197 sector of regulator 110."""
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import sys

from islands import kind
from nominations import FOLDER, MANIFEST, unopposed_demand, withdrawals
from read import SCN, check, value
from structural import audit, load

T_K = 281.15
R = 8.31446261815324


def papay_bounds(nodes, max_bar):
    """Bound rho/rho_normal for every homogeneous molar blend of the published sources."""
    gases = [e for e in nodes.values() if kind(e) == "source"]
    check(len(gases) == 11, "gas sources")
    pc = [value(e, "pseudocriticalPressure", "bar") for e in gases]
    tr = [T_K / value(e, "pseudocriticalTemperature", "K") for e in gases]
    v = [value(e, "molarMass", "kg_per_kmol") / 1000 / value(e, "normDensity", "kg_per_m_cube")
         for e in gases]
    # Z = 1 - a p + b p². Independent extrema widen, never narrow, the range.
    a = [3.52 * 10**(-0.9813*t) / p for t in (min(tr), max(tr)) for p in (min(pc), max(pc))]
    b = [0.274 * 10**(-0.8157*t) / p**2 for t in (min(tr), max(tr)) for p in (min(pc), max(pc))]
    check(max(a)**2 < 4*min(b) and max(b)*max_bar**2 < 1, "positive Z and increasing density")

    def ratio(p, upper):
        check(0 <= p <= max_bar, "outside verified pressure range")
        ca, cb, volume = (max(a), min(b), max(v)) if upper else (min(a), max(b), min(v))
        return 1e5*p*volume / (R*T_K*(1 - ca*p + cb*p**2))

    return ratio


def inventory(nodes, links, area):
    pipes = [e for e in links.values() if kind(e) == "pipe" and e.get("from") in area]
    check(len(pipes) == 26 and all(e.get("to") in area for e in pipes), "pipe coverage")
    limit = {k: value(nodes[k], "pressureMax", "bar") for k in area}
    floor = {k: value(nodes[k], "pressureMin", "bar") for k in area}
    for e in pipes:
        for k in (e.get("from"), e.get("to")):
            limit[k] = min(limit[k], value(e, "pressureMax", "bar"))
            check(floor[k] <= limit[k], "empty pressure interval")
    ratio = papay_bounds(nodes, max(value(e, "pressureMax", "bar") for e in pipes))
    cells, volume, low, high = 0, 0., 0., 0.
    for e in pipes:
        i, j = e.get("from"), e.get("to")
        length = value(e, "length", "km") * 1000
        count = math.ceil(length/2000)
        size = length * math.pi * (value(e, "diameter", "mm")/2000)**2
        # The two endpoints each weigh half a cell. Interior faces weigh a full cell.
        # Zero is a relaxed lower bound at an interior face, never a proposed state.
        low += size/count * (ratio(floor[i], False) + ratio(floor[j], False))/2
        high += size/count * ((ratio(limit[i], True) + ratio(limit[j], True))/2
                              + (count-1)*ratio(value(e, "pressureMax", "bar"), True))
        cells += count
        volume += size
    return dict(pipes=len(pipes), cells=cells, volume_m3=volume, temperature_K=T_K,
                initial_ceiling_normal_m3=high, final_floor_normal_m3=low,
                available_ceiling_normal_m3=math.ceil(high-low))


def screen_inventory(dat):
    nodes, links, reference, decisions = load(dat)
    proof = audit(nodes, links, reference, decisions)
    cuts = proof["strict_bypass_conflicts"]
    check(cuts["controlValve_28"]["cut"]["nodes"] == ["sink_178"], "storage at 178")
    area = set(cuts["controlValve_110"]["cut"]["nodes"])
    stock = inventory(nodes, links, area)
    available = stock["available_ceiling_normal_m3"]
    expected = {key: "entry" if kind(nodes[key]) == "source" else "exit" for key in reference}
    services = sorted(area & expected.keys())
    counts, undecided, manifest = Counter(), [], sha256()
    excluded, remaining = [], []
    for path in sorted((dat / FOLDER).glob("*.scn")):
        raw = path.read_bytes()
        manifest.update(f"{sha256(raw).hexdigest()}  {path.name}\n".encode("ascii"))
        flows = withdrawals(raw, expected)
        rate = unopposed_demand(flows, services)
        check(rate and rate > 0 and flows["sink_178"] >= 0, "unexpected service sign")
        day = 24 * rate
        short = day > available
        blocked = flows["sink_178"] > 0
        counts[("both" if blocked else "only_110") if short else
               ("only_28" if blocked else "undecided")] += 1
        (excluded if short else remaining).append((day, path.name))
        if not blocked and not short:
            undecided.append(path.name)
    check(sum(counts.values()) == 2859 and manifest.hexdigest() == MANIFEST, "nomination manifest")

    def example(pair):
        day, name = pair
        return dict(nomination=name, demand_normal_m3_24h=str(day.normalize()),
                    constant_rate_hours_ceiling=float(24 * available / day))

    return dict(input_sha256=proof["input_sha256"], scn_manifest_sha256=MANIFEST,
                stock_110=stock, counts=counts, undecided=undecided,
                smallest_over_ceiling=example(min(excluded)),
                largest_at_or_below_ceiling=example(max(remaining)),
                highest_demand=example(max(excluded)),
                c05=example((24 * unopposed_demand(reference, services), Path(SCN).name)),
                global_physical_feasibility="unassessed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("inventory.py DAT")
    print(json.dumps(screen_inventory(Path(sys.argv[1])), indent=2, allow_nan=False))
